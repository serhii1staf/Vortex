#![cfg(windows)]

use std::collections::BTreeSet;
use std::mem::{size_of, zeroed};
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

