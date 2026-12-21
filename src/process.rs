#![cfg(windows)]

use std::collections::BTreeSet;
use std::mem::{size_of, zeroed};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use crate::model::{GpuPreference, ProcessPriority};
use crate::win32::*;

pub fn set_priority(priority: ProcessPriority) -> Result<(), String> {
    let process = unsafe { GetCurrentProcess() };
    if process.is_null() {
        return Err("GetCurrentProcess failed".into());
    }
    // Never use REALTIME_PRIORITY_CLASS: it can starve the Windows UI and other
    // processes. The available choices are intentionally conservative.
    if unsafe { SetPriorityClass(process, priority.windows_value()) } == FALSE {
        return Err(format!("SetPriorityClass failed (Windows error {})", unsafe {
            GetLastError()
        }));
    }
    Ok(())
}

pub fn process_memory_mb() -> u64 {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot.is_null() {
        return process_working_set(unsafe { GetCurrentProcessId() }).unwrap_or(0) / (1024 * 1024);
    }
    let current = unsafe { GetCurrentProcessId() };
    let mut entry: PROCESSENTRY32W = unsafe { zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let mut entries = Vec::new();
    let mut has_entries = unsafe { Process32FirstW(snapshot, &mut entry) } != FALSE;
    while has_entries {
        entries.push(entry);
        has_entries = unsafe { Process32NextW(snapshot, &mut entry) } != FALSE;
    }
    unsafe { CloseHandle(snapshot) };

    let mut descendants = BTreeSet::new();
    descendants.insert(current);
    // CEF children are normally direct children. A few passes also cover a
    // helper that was created by another helper without touching other processes.
    for _ in 0..8 {
        let mut changed = false;
        for item in &entries {
            if descendants.contains(&item.th32ParentProcessID)
                && descendants.insert(item.th32ProcessID)
            {
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut bytes = 0u64;
    for pid in descendants {
        bytes = bytes.saturating_add(process_working_set(pid).unwrap_or(0));
    }
    bytes / (1024 * 1024)
}

pub fn process_count() -> usize {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot.is_null() {
        return 1;
    }
    let current = unsafe { GetCurrentProcessId() };
    let mut entry: PROCESSENTRY32W = unsafe { zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let mut count = 0usize;
    let mut has_entries = unsafe { Process32FirstW(snapshot, &mut entry) } != FALSE;
    while has_entries {
        if entry.th32ProcessID == current || entry.th32ParentProcessID == current {
            count += 1;
        }
        has_entries = unsafe { Process32NextW(snapshot, &mut entry) } != FALSE;
    }
    unsafe { CloseHandle(snapshot) };
    count.max(1)
}

fn process_working_set(pid: u32) -> Option<u64> {
    let access = PROCESS_QUERY_INFORMATION | PROCESS_VM_READ;
    let process = unsafe { OpenProcess(access, FALSE, pid) };
    let process = if process.is_null() {
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid) }
    } else {
        process
    };
    if process.is_null() {
        return None;
    }
    let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { zeroed() };
    counters.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let size = counters.cb;
    let ok = unsafe { GetProcessMemoryInfo(process, &mut counters, size) } != FALSE;
    unsafe { CloseHandle(process) };
    if ok {
        Some(counters.WorkingSetSize as u64)
    } else {
        None
    }
}

pub fn total_ram_mb() -> u64 {
    let mut status: MEMORYSTATUSEX = unsafe { zeroed() };
    status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut status) } == FALSE {
        return 0;
    }
    status.ullTotalPhys / (1024 * 1024)
}

/// Windows' system-wide memory load, not just Vortex's working set.
pub fn memory_load_percent() -> Option<f32> {
    let mut status: MEMORYSTATUSEX = unsafe { zeroed() };
    status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut status) } == FALSE {
        None
    } else {
        Some(status.dwMemoryLoad as f32)
    }
}

struct CpuSample {
    idle: u64,
    kernel: u64,
    user: u64,
    sampled_at: Instant,
}

fn filetime_value(value: FILETIME) -> u64 {
    ((value.dwHighDateTime as u64) << 32) | value.dwLowDateTime as u64
}

fn read_cpu_times() -> Option<(u64, u64, u64)> {
    let mut idle: FILETIME = unsafe { zeroed() };
    let mut kernel: FILETIME = unsafe { zeroed() };
    let mut user: FILETIME = unsafe { zeroed() };
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == FALSE {
        return None;
    }
    Some((
        filetime_value(idle),
        filetime_value(kernel),
        filetime_value(user),
    ))
}

/// System CPU utilization between two timer samples. The first call only
/// establishes a baseline and returns None rather than inventing a value.
pub fn cpu_usage_percent() -> Option<f32> {
    let (idle, kernel, user) = read_cpu_times()?;
    static STATE: OnceLock<Mutex<CpuSample>> = OnceLock::new();
    let state = STATE.get_or_init(|| {
        Mutex::new(CpuSample {
            idle,
            kernel,
            user,
            sampled_at: Instant::now(),
        })
    });
    let mut state = state.lock().ok()?;
    let now = Instant::now();
    let idle_delta = idle.saturating_sub(state.idle);
    let kernel_delta = kernel.saturating_sub(state.kernel);
    let user_delta = user.saturating_sub(state.user);
    let total_delta = kernel_delta.saturating_add(user_delta);
    let elapsed = now.duration_since(state.sampled_at);
    state.idle = idle;
    state.kernel = kernel;
    state.user = user;
    state.sampled_at = now;
    if total_delta == 0 || elapsed.is_zero() {
        return None;
    }
    let usage = 100.0
        * (1.0 - idle_delta as f64 / total_delta as f64)
            .clamp(0.0, 1.0);
    Some(usage as f32)
}

/// CEF exposes page frame timing, but not adapter utilization. Keep this
/// explicit instead of presenting a guessed GPU percentage to the user.
pub fn gpu_utilization_percent() -> Option<f32> {
    None
}

pub fn available_parallelism() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)
}

pub fn apply_gpu_preference(preference: GpuPreference) -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let executable = wide_path(&executable);
    let subkey = wide("Software\\Microsoft\\DirectX\\UserGpuPreferences");
    let value_name = executable;
    let key = unsafe { hkey(HKEY_CURRENT_USER) };
    let mut opened = std::ptr::null_mut();
    let mut disposition = 0u32;
    let result = unsafe {
        RegCreateKeyExW(
            key,
            subkey.as_ptr(),
            0,
            std::ptr::null(),
            0,
            KEY_SET_VALUE,
            std::ptr::null_mut(),
            &mut opened,
            &mut disposition,
        )
    };
    if result != ERROR_SUCCESS {
        return Err(format!("Cannot open Windows GPU preference key (error {result})"));
    }
    let result = match preference.windows_value() {
        Some(value) => {
            let value: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = unsafe {
                std::slice::from_raw_parts(value.as_ptr() as *const u8, value.len() * 2)
            };
            unsafe {
                RegSetValueExW(
                    opened,
                    value_name.as_ptr(),
                    0,
                    REG_SZ,
                    bytes.as_ptr(),
                    bytes.len() as u32,
                )
            }
        }
        None => {
            let result = unsafe { RegDeleteValueW(opened, value_name.as_ptr()) };
            if result == ERROR_FILE_NOT_FOUND {
                ERROR_SUCCESS
            } else {
                result
            }
        }
    };
    unsafe { RegCloseKey(opened) };
    if result != ERROR_SUCCESS {
        return Err(format!("Cannot save Windows GPU preference (error {result})"));
    }
    Ok(())
}

fn hkey(value: usize) -> HKEY {
    value as HKEY
}

