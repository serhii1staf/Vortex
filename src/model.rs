use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GraphicsBackend {
    Auto,
    D3D11,
    Software,
}

impl GraphicsBackend {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::D3D11 => "d3d11",
            Self::Software => "software",
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "auto" => Ok(Self::Auto),
            "d3d11" => Ok(Self::D3D11),
            "software" => Ok(Self::Software),
            _ => Err(format!("unknown graphics backend: {value}")),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GpuPreference {
    System,
    HighPerformance,
    MinimumPower,
}

impl GpuPreference {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::HighPerformance => "high",
            Self::MinimumPower => "power",
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "system" => Ok(Self::System),
            "high" => Ok(Self::HighPerformance),
            "power" => Ok(Self::MinimumPower),
            _ => Err(format!("unknown GPU preference: {value}")),
        }
    }

    /// Windows UserGpuPreferences value. This is a preference, not a promise
    /// that a particular adapter will be used by every Chromium process.
    pub fn windows_value(self) -> Option<&'static str> {
        match self {
            Self::System => None,
            Self::MinimumPower => Some("GpuPreference=1;"),
            Self::HighPerformance => Some("GpuPreference=2;"),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrameMode {
    System,
    LowLatency,
    Uncapped,
}

impl FrameMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::LowLatency => "low_latency",
            Self::Uncapped => "uncapped",
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "system" => Ok(Self::System),
            "low_latency" => Ok(Self::LowLatency),
            "uncapped" => Ok(Self::Uncapped),
            _ => Err(format!("unknown frame mode: {value}")),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProcessPriority {
    Normal,
    AboveNormal,
    High,
    BelowNormal,
    Idle,
}

impl ProcessPriority {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::AboveNormal => "above_normal",
            Self::High => "high",
            Self::BelowNormal => "below_normal",
            Self::Idle => "idle",
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "normal" => Ok(Self::Normal),
            "above_normal" => Ok(Self::AboveNormal),
            "high" => Ok(Self::High),
            "below_normal" => Ok(Self::BelowNormal),
            "idle" => Ok(Self::Idle),
            _ => Err(format!("unknown process priority: {value}")),
        }
    }

    #[cfg(windows)]
    pub fn windows_value(self) -> u32 {
        use crate::win32::{
            BELOW_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS, IDLE_PRIORITY_CLASS,
            NORMAL_PRIORITY_CLASS, ABOVE_NORMAL_PRIORITY_CLASS,
        };
        match self {
            Self::Normal => NORMAL_PRIORITY_CLASS,
            Self::AboveNormal => ABOVE_NORMAL_PRIORITY_CLASS,
            Self::High => HIGH_PRIORITY_CLASS,
            Self::BelowNormal => BELOW_NORMAL_PRIORITY_CLASS,
            Self::Idle => IDLE_PRIORITY_CLASS,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Preset {
    Balanced,
    Performance,
    Compatibility,
    Efficient,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UiTheme {
    Warm,
    GreenBlue,
    Midnight,
    Violet,
    Forest,
    Crimson,
}

impl UiTheme {
    pub const ALL: [Self; 6] = [
        Self::Warm,
        Self::GreenBlue,
        Self::Midnight,
        Self::Violet,
        Self::Forest,
        Self::Crimson,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Warm => "warm",
            Self::GreenBlue => "green_blue",
            Self::Midnight => "midnight",
            Self::Violet => "violet",
            Self::Forest => "forest",
            Self::Crimson => "crimson",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|theme| *theme == self).unwrap_or(0)
    }

    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Self::Warm)
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|theme| theme.as_str() == value)
            .ok_or_else(|| format!("unknown UI theme: {value}"))
    }
}

/// Application-wide preferences are kept separately from per-game profiles so
/// changing a theme does not rewrite every saved game.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UiPreferences {
    pub theme: UiTheme,
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self { theme: UiTheme::Warm }
    }
}

impl UiPreferences {
    pub fn load(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref();
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Self::default())
            }
            Err(error) => return Err(error),
        };
        let mut preferences = Self::default();
        for (line_number, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let (key, value) = line.split_once('=').ok_or_else(|| {
                invalid_data(format!("invalid UI setting at line {}", line_number + 1))
            })?;
            if key.trim() == "theme" {
                preferences.theme = UiTheme::parse(value.trim()).map_err(invalid_data)?;
            }
        }
        Ok(preferences)
    }

    pub fn save(&self, path: impl AsRef<Path>) -> io::Result<()> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension("tmp");
        fs::write(&temporary, format!("# Vortex UI preferences v1\ntheme={}\n", self.theme.as_str()))?;
        if path.exists() {
            let backup = path.with_extension("bak");
            let _ = fs::rename(path, backup);
        }
        match fs::rename(&temporary, path) {
            Ok(()) => Ok(()),
            Err(error) => {
                let backup = path.with_extension("bak");
                let _ = fs::rename(backup, path);
                Err(error)
            }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameProfile {
    pub id: String,
    pub name: String,
    pub url: String,
    pub graphics_backend: GraphicsBackend,
    pub gpu_preference: GpuPreference,
    pub frame_mode: FrameMode,
    pub vsync: bool,
    pub low_latency: bool,
    pub hardware_acceleration: bool,
    pub webgpu: bool,
    pub allow_unsupported_gpu: bool,
    pub process_priority: ProcessPriority,
    pub cache_enabled: bool,
    pub shader_cache_enabled: bool,
    pub cache_size_mb: u32,
    pub monitor: bool,
    pub resource_saver: bool,
    pub disable_background_throttling: bool,
}

impl Default for GameProfile {
    fn default() -> Self {
        Self {
            id: "default".into(),
            name: "По умолчанию".into(),
            url: String::new(),
            graphics_backend: GraphicsBackend::Auto,
            gpu_preference: GpuPreference::System,
            frame_mode: FrameMode::System,
            vsync: true,
            low_latency: false,
            hardware_acceleration: true,
            webgpu: false,
            allow_unsupported_gpu: false,
            process_priority: ProcessPriority::Normal,
            cache_enabled: true,
            shader_cache_enabled: true,
            cache_size_mb: 256,
            monitor: true,
            resource_saver: true,
            disable_background_throttling: false,
        }
    }
}

impl GameProfile {
    pub fn apply_preset(&mut self, preset: Preset) {
        match preset {
            Preset::Balanced => {
                self.graphics_backend = GraphicsBackend::Auto;
                self.gpu_preference = GpuPreference::System;
                self.frame_mode = FrameMode::System;
                self.vsync = true;
                self.low_latency = false;
                self.hardware_acceleration = true;
                self.webgpu = false;
                self.allow_unsupported_gpu = false;
                self.cache_enabled = true;
                self.shader_cache_enabled = true;
                self.cache_size_mb = 256;
                self.resource_saver = true;
                self.disable_background_throttling = false;
            }
            Preset::Performance => {
                self.graphics_backend = GraphicsBackend::Auto;
                self.gpu_preference = GpuPreference::HighPerformance;
                self.frame_mode = FrameMode::LowLatency;
                self.vsync = false;
                self.low_latency = true;
                self.hardware_acceleration = true;
                self.webgpu = false;
                self.allow_unsupported_gpu = false;
                self.cache_enabled = true;
                self.shader_cache_enabled = true;
                self.cache_size_mb = 1024;
                self.resource_saver = false;
                self.disable_background_throttling = true;
            }
            Preset::Compatibility => {
                self.graphics_backend = GraphicsBackend::Software;
                self.gpu_preference = GpuPreference::MinimumPower;
                self.frame_mode = FrameMode::System;
                self.vsync = true;
                self.low_latency = false;
                self.hardware_acceleration = false;
                self.webgpu = false;
                self.allow_unsupported_gpu = false;
                self.cache_enabled = true;
                self.shader_cache_enabled = false;
                self.cache_size_mb = 256;
                self.resource_saver = true;
                self.disable_background_throttling = false;
            }
            Preset::Efficient => {
                // Keep hardware acceleration for games, but reduce background
                // work, cache growth and the Windows GPU power preference.
                self.graphics_backend = GraphicsBackend::Auto;
                self.gpu_preference = GpuPreference::MinimumPower;
                self.frame_mode = FrameMode::System;
                self.vsync = true;
                self.low_latency = false;
                self.hardware_acceleration = true;
                self.webgpu = false;
                self.allow_unsupported_gpu = false;
                self.cache_enabled = true;
                self.shader_cache_enabled = true;
                self.cache_size_mb = 256;
                self.resource_saver = true;
                self.disable_background_throttling = false;
            }
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.id.is_empty()
            || !self
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err("ID профиля может содержать только буквы, цифры, '-' или '_'".into());
        }
        if self.name.trim().is_empty() || self.name.len() > 160 {
            return Err("Название профиля должно содержать от 1 до 160 символов".into());
        }
        if !(64..=4096).contains(&self.cache_size_mb) {
            return Err("Размер кэша должен быть от 64 до 4096 МБ".into());
        }
        if !self.url.is_empty() {
            normalize_url(&self.url)?;
        }
        Ok(())
    }

    /// Switches are deliberately explicit. Unsupported or merely cosmetic
    /// settings are not translated into flags that look like they do something.
    pub fn to_switches(&self) -> Vec<String> {
        let mut switches = vec![
            "no-first-run".into(),
            "no-default-browser-check".into(),
            "disable-session-crashed-bubble".into(),
            "disable-component-update".into(),
        ];
        if self.resource_saver {
            // These switches reduce background network activity and the number
            // of renderer processes. They do not claim to cap GPU memory: a
            // game's own renderer and driver allocation remain authoritative.
            switches.extend([
                "disable-background-networking".into(),
                "disable-sync".into(),
                "disable-default-apps".into(),
                "renderer-process-limit=2".into(),
            ]);
        }

        if self.hardware_acceleration {
            switches.push("enable-gpu".into());
            match self.graphics_backend {
                GraphicsBackend::Auto => {}
                GraphicsBackend::D3D11 => {
                    switches.push("use-gl=angle".into());
                    switches.push("use-angle=d3d11".into());
                }
                GraphicsBackend::Software => {
                    switches.push("disable-gpu".into());
                    switches.push("disable-gpu-compositing".into());
                }
            }
        } else {
            switches.push("disable-gpu".into());
            switches.push("disable-gpu-compositing".into());
        }

        if self.allow_unsupported_gpu && self.hardware_acceleration {
            switches.push("ignore-gpu-blocklist".into());
        }
        if !self.vsync || self.frame_mode != FrameMode::System || self.low_latency {
            switches.push("disable-gpu-vsync".into());
        }
        if self.frame_mode == FrameMode::Uncapped {
            // Experimental: this removes Chromium's frame-rate limit, not a
            // guarantee of 200–240 FPS or of a stable frame time.
            switches.push("disable-frame-rate-limit".into());
        }
        if self.low_latency {
            switches.push("enable-zero-copy".into());
        }
        if self.disable_background_throttling {
            switches.extend([
                "disable-background-timer-throttling".into(),
                "disable-backgrounding-occluded-windows".into(),
                "disable-renderer-backgrounding".into(),
            ]);
        }
        if self.webgpu && self.hardware_acceleration {
            // WebGPU is still experimental in some game/driver combinations.
            switches.push("enable-unsafe-webgpu".into());
        }
        if !self.shader_cache_enabled {
            switches.push("disable-gpu-shader-disk-cache".into());
        } else {
            switches.push(format!("gpu-disk-cache-size-kb={}", self.cache_size_mb * 1024));
        }
        if self.cache_enabled {
            let bytes = self.cache_size_mb as u64 * 1024 * 1024;
            switches.push(format!("disk-cache-size={bytes}"));
            switches.push(format!("media-cache-size={bytes}"));
        } else {
            switches.push("disable-application-cache".into());
        }
        switches
    }
}

/// Normalize and validate a game URL. Only HTTP(S) is accepted: this prevents
/// accidental execution of javascript:, data:, file: and browser-internal URLs.
pub fn normalize_url(input: &str) -> Result<String, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err("Введите ссылку на игру".into());
    }
    if input.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("Ссылка содержит пробелы или управляющие символы".into());
    }
    // Backslashes are treated as path separators by special URL schemes and
    // are a common source of host-confusion attacks.
    if input.contains('\\') {
        return Err("Обратные слеши в ссылках на игры запрещены".into());
    }

    let mut with_scheme = if input.contains("://") {
        input.to_string()
    } else {
        format!("https://{input}")
    };

    // Older builds could save a pasted URL twice as
    // https://host/pathhttps://host/path. Repair that exact duplicate safely;
    // reject any other embedded scheme rather than sending a malformed route.
    if let Some(scheme_end) = with_scheme.find("://").map(|index| index + 3) {
        let rest = &with_scheme[scheme_end..];
        let authority_end = rest
            .find(|c| matches!(c, '/' | '?' | '#'))
            .unwrap_or(rest.len());
        let path_start = scheme_end + authority_end;
        let tail = &with_scheme[path_start..];
        let path_len = tail
            .find(|c| matches!(c, '?' | '#'))
            .unwrap_or(tail.len());
        let path_end = path_start + path_len;
        let path = &with_scheme[path_start..path_end];
        let nested = path
            .find("https://")
            .or_else(|| path.find("http://"))
            .map(|offset| path_start + offset);
        if let Some(index) = nested {
            let prefix = &with_scheme[..index];
            let suffix = &with_scheme[index..];
            if prefix == suffix {
                with_scheme.truncate(index);
            } else {
                return Err("Ссылка содержит второй адрес внутри пути. Проверьте ссылку игры.".into());
            }
        }
    }

    let (scheme, rest) = with_scheme
        .split_once("://")
        .ok_or_else(|| "Ссылка должна использовать HTTP или HTTPS".to_string())?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return Err("Разрешены только HTTP и HTTPS".into());
    }
    let authority_end = rest
        .find(|c| matches!(c, '/' | '?' | '#'))
        .unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() || authority.contains('@') {
        return Err("Укажите хост без имени пользователя и пароля".into());
    }
    let host = if let Some(bracketed) = authority.strip_prefix('[') {
        let end = bracketed
            .find(']')
            .ok_or_else(|| "Некорректный IPv6-хост".to_string())?;
        if bracketed[end + 1..].contains(':') {
            // A port after the closing bracket is valid; anything else is not.
            let suffix = &bracketed[end + 1..];
            if !suffix.strip_prefix(':').is_some_and(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())) {
                return Err("Некорректный IPv6-хост или порт".into());
            }
        }
        &bracketed[..end]
    } else {
        let host_end = authority.find(':').unwrap_or(authority.len());
        let host = &authority[..host_end];
        if let Some(port) = authority.get(host_end..).and_then(|s| s.strip_prefix(':')) {
            if port.is_empty() || !port.chars().all(|c| c.is_ascii_digit()) {
                return Err("Некорректный порт ссылки".into());
            }
        }
        host
    };
    if host.is_empty() || host.chars().any(|c| c == '/' || c == '?' || c == '#') {
        return Err("Некорректный хост ссылки".into());
    }
    Ok(with_scheme)
}

pub fn profile_id_for_url(url: &str) -> Result<String, String> {
    let normalized = normalize_url(url)?;
    let rest = normalized.split_once("://").map(|x| x.1).unwrap_or(&normalized);
    let authority = rest.split(|c| matches!(c, '/' | '?' | '#')).next().unwrap_or(rest);
    let host = authority
        .trim_start_matches('[')
        .split(']')
        .next()
        .unwrap_or(authority)
        .split(':')
        .next()
        .unwrap_or("game");
    let mut hash = 0xcbf29ce484222325u64;
    for byte in normalized.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    let safe_host: String = host
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' })
        .collect();
    Ok(format!("{}-{:016x}", safe_host.to_ascii_lowercase(), hash))
}

fn escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

fn unescape(value: &str) -> Result<String, String> {
    let mut output = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            output.push(c);
            continue;
        }
        match chars.next() {
            Some('\\') => output.push('\\'),
            Some('n') => output.push('\n'),
            Some('r') => output.push('\r'),
            _ => return Err("invalid escape in profile file".into()),
        }
    }
    Ok(output)
}

#[derive(Debug)]
pub struct ProfileStore {
    path: PathBuf,
    profiles: BTreeMap<String, GameProfile>,
}

impl ProfileStore {
    pub fn load(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        let mut profiles = BTreeMap::new();
        profiles.insert("default".into(), GameProfile::default());
        let mut repaired_legacy_url = false;
        match fs::read_to_string(&path) {
            Ok(text) => {
                for mut profile in parse_profiles(&text).map_err(invalid_data)? {
                    if !profile.url.is_empty() {
                        let normalized = normalize_url(&profile.url).map_err(invalid_data)?;
                        if normalized != profile.url {
                            profile.url = normalized;
                            profile.id = profile_id_for_url(&profile.url).map_err(invalid_data)?;
                            repaired_legacy_url = true;
                        }
                    }
                    profiles.insert(profile.id.clone(), profile);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        let store = Self { path, profiles };
        if repaired_legacy_url {
            store.save()?;
        }
        Ok(store)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn profiles(&self) -> &BTreeMap<String, GameProfile> {
        &self.profiles
    }

    pub fn get(&self, id: &str) -> Option<&GameProfile> {
        self.profiles.get(id)
    }

    pub fn upsert(&mut self, profile: GameProfile) -> Result<(), String> {
        profile.validate()?;
        self.profiles.insert(profile.id.clone(), profile);
        self.save().map_err(|e| e.to_string())
    }

    pub fn profile_for_url(&mut self, url: &str) -> Result<GameProfile, String> {
        let normalized = normalize_url(url)?;
        let id = profile_id_for_url(&normalized)?;
        if let Some(profile) = self.profiles.get(&id) {
            return Ok(profile.clone());
        }
        let mut profile = self
            .profiles
            .get("default")
            .cloned()
            .unwrap_or_default();
        profile.id = id.clone();
        profile.name = normalized
            .split_once("://")
            .map(|x| x.1)
            .and_then(|rest| rest.split(|c| matches!(c, '/' | '?' | '#')).next())
            .unwrap_or("Game")
            .split(':')
            .next()
            .unwrap_or("Game")
            .to_string();
        profile.url = normalized;
        profile.validate()?;
        self.profiles.insert(id, profile.clone());
        self.save().map_err(|e| e.to_string())?;
        Ok(profile)
    }

    pub fn save(&self) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut text = String::from("# Vortex profiles v1\n# Values are escaped; no network telemetry is stored.\n");
        for profile in self.profiles.values() {
            profile.validate().map_err(invalid_data)?;
            text.push_str(&format!("\n[{}]\n", profile.id));
            text.push_str(&format!("name={}\n", escape(&profile.name)));
            text.push_str(&format!("url={}\n", escape(&profile.url)));
            text.push_str(&format!("graphics_backend={}\n", profile.graphics_backend.as_str()));
            text.push_str(&format!("gpu_preference={}\n", profile.gpu_preference.as_str()));
            text.push_str(&format!("frame_mode={}\n", profile.frame_mode.as_str()));
            text.push_str(&format!("vsync={}\n", profile.vsync));
            text.push_str(&format!("low_latency={}\n", profile.low_latency));
            text.push_str(&format!("hardware_acceleration={}\n", profile.hardware_acceleration));
            text.push_str(&format!("webgpu={}\n", profile.webgpu));
            text.push_str(&format!("allow_unsupported_gpu={}\n", profile.allow_unsupported_gpu));
            text.push_str(&format!("process_priority={}\n", profile.process_priority.as_str()));
            text.push_str(&format!("cache_enabled={}\n", profile.cache_enabled));
            text.push_str(&format!("shader_cache_enabled={}\n", profile.shader_cache_enabled));
            text.push_str(&format!("cache_size_mb={}\n", profile.cache_size_mb));
            text.push_str(&format!("monitor={}\n", profile.monitor));
            text.push_str(&format!("resource_saver={}\n", profile.resource_saver));
            text.push_str(&format!("disable_background_throttling={}\n", profile.disable_background_throttling));
        }
        let temporary = self.path.with_extension("tmp");
        {
            let mut file = fs::File::create(&temporary)?;
            use std::io::Write;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
        }
        // Rename is atomic on the supported local filesystems. Keep a backup
        // so a failed Windows rename does not destroy the previous profiles.
        let backup = self.path.with_extension("bak");
        if self.path.exists() {
            let _ = fs::rename(&self.path, &backup);
        }
        match fs::rename(&temporary, &self.path) {
            Ok(()) => {
                let _ = fs::remove_file(backup);
                Ok(())
            }
            Err(error) => {
                let _ = fs::rename(&backup, &self.path);
                Err(error)
            }
        }
    }
}

fn invalid_data(error: impl fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}

fn parse_profiles(text: &str) -> Result<Vec<GameProfile>, String> {
    let mut result = Vec::new();
    let mut current: Option<GameProfile> = None;
    for (line_number, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            if let Some(profile) = current.take() {
                result.push(profile);
            }
            let id = &line[1..line.len() - 1];
            if id.is_empty() {
                return Err(format!("empty profile section at line {}", line_number + 1));
            }
            let mut profile = GameProfile::default();
            profile.id = id.to_string();
            current = Some(profile);
            continue;
        }
        let profile = current.as_mut().ok_or_else(|| {
            format!("setting outside a profile at line {}", line_number + 1)
        })?;
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| format!("invalid setting at line {}", line_number + 1))?;
        let value = unescape(value)?;
        let parse_bool = |v: &str| match v {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(format!("invalid boolean at line {}", line_number + 1)),
        };
        match key {
            "name" => profile.name = value,
            "url" => profile.url = value,
            "graphics_backend" => profile.graphics_backend = GraphicsBackend::parse(&value)?,
            "gpu_preference" => profile.gpu_preference = GpuPreference::parse(&value)?,
            "frame_mode" => profile.frame_mode = FrameMode::parse(&value)?,
            "vsync" => profile.vsync = parse_bool(&value)?,
            "low_latency" => profile.low_latency = parse_bool(&value)?,
            "hardware_acceleration" => profile.hardware_acceleration = parse_bool(&value)?,
            "webgpu" => profile.webgpu = parse_bool(&value)?,
            "allow_unsupported_gpu" => profile.allow_unsupported_gpu = parse_bool(&value)?,
            "process_priority" => profile.process_priority = ProcessPriority::parse(&value)?,
            "cache_enabled" => profile.cache_enabled = parse_bool(&value)?,
            "shader_cache_enabled" => profile.shader_cache_enabled = parse_bool(&value)?,
            "cache_size_mb" => {
                profile.cache_size_mb = value
                    .parse()
                    .map_err(|_| format!("invalid cache size at line {}", line_number + 1))?
            }
            "monitor" => profile.monitor = parse_bool(&value)?,
            "resource_saver" => profile.resource_saver = parse_bool(&value)?,
            "disable_background_throttling" => {
                profile.disable_background_throttling = parse_bool(&value)?
            }
            // Unknown fields are ignored to permit forward-compatible profiles.
            _ => {}
        }
    }
    if let Some(profile) = current.take() {
        result.push(profile);
    }
    for profile in &result {
        profile.validate()?;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_filters_urls() {
        assert_eq!(normalize_url("example.com/game").unwrap(), "https://example.com/game");
        assert_eq!(normalize_url("http://localhost:8080").unwrap(), "http://localhost:8080");
        assert_eq!(
            normalize_url("https://www.spawn.co/@creator/gamehttps://www.spawn.co/@creator/game").unwrap(),
            "https://www.spawn.co/@creator/game",
        );
        assert!(normalize_url("https://example.com/pathhttps://other.test/page").is_err());
        for bad in ["", "javascript:alert(1)", "data:text/html,x", "file:///etc/passwd", "https://user@example.com", "https://example.com\\@evil.test"] {
            assert!(normalize_url(bad).is_err(), "accepted {bad}");
        }
    }

    #[test]
    fn profile_ids_are_stable_and_safe() {
        let a = profile_id_for_url("https://example.com/a").unwrap();
        let b = profile_id_for_url("https://example.com/a").unwrap();
        assert_eq!(a, b);
        assert!(a.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        assert_ne!(a, profile_id_for_url("https://example.com/b").unwrap());
    }

    #[test]
    fn switches_reflect_real_settings() {
        let mut profile = GameProfile::default();
        profile.frame_mode = FrameMode::Uncapped;
        profile.vsync = false;
        profile.webgpu = true;
        profile.shader_cache_enabled = false;
        let switches = profile.to_switches();
        assert!(switches.contains(&"disable-frame-rate-limit".into()));
        assert!(switches.contains(&"disable-gpu-vsync".into()));
        assert!(switches.contains(&"enable-unsafe-webgpu".into()));
        assert!(switches.contains(&"disable-gpu-shader-disk-cache".into()));

        profile.hardware_acceleration = false;
        let software = profile.to_switches();
        assert!(software.contains(&"disable-gpu".into()));
        assert!(!software.contains(&"enable-gpu".into()));
    }

    #[test]
    fn profile_round_trip() {
        let directory = std::env::temp_dir().join(format!("vortex-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("profiles.conf");
        let mut store = ProfileStore::load(&path).unwrap();
        let mut profile = GameProfile::default();
        profile.id = "test-game".into();
        profile.name = "A \\ game\n".into();
        profile.url = "https://example.com/game".into();
        profile.cache_size_mb = 1024;
        store.upsert(profile.clone()).unwrap();
        let loaded = ProfileStore::load(&path).unwrap();
        assert_eq!(loaded.get("test-game"), Some(&profile));
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn repairs_legacy_duplicate_url_profiles_on_load() {
        let directory = std::env::temp_dir().join(format!("vortex-repair-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("profiles.conf");
        let duplicate = "https://www.spawn.co/@creator/gamehttps://www.spawn.co/@creator/game";
        fs::write(
            &path,
            format!("[legacy-spawn]\nname=Spawn\nurl={duplicate}\n"),
        )
        .unwrap();

        let store = ProfileStore::load(&path).unwrap();
        assert!(store.profiles().values().any(|profile| {
            profile.url == "https://www.spawn.co/@creator/game"
        }));
        let saved = fs::read_to_string(&path).unwrap();
        assert!(!saved.contains(duplicate));
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn rejects_unsafe_cache_sizes() {
        let mut profile = GameProfile::default();
        profile.cache_size_mb = 1;
        assert!(profile.validate().is_err());
        profile.cache_size_mb = 4096;
        assert!(profile.validate().is_ok());
    }

    #[test]
    fn ui_preferences_round_trip() {
        let directory = std::env::temp_dir().join(format!("vortex-ui-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("ui.conf");
        for theme in UiTheme::ALL {
            let preferences = UiPreferences { theme };
            preferences.save(&path).unwrap();
            assert_eq!(UiPreferences::load(&path).unwrap(), preferences);
        }
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn efficient_preset_keeps_hardware_but_limits_background_work() {
        let mut profile = GameProfile::default();
        profile.apply_preset(Preset::Efficient);
        assert!(profile.hardware_acceleration);
        assert!(profile.resource_saver);
        assert!(!profile.disable_background_throttling);
        assert_eq!(profile.cache_size_mb, 256);
        let switches = profile.to_switches();
        assert!(switches.contains(&"renderer-process-limit=2".into()));
        assert!(switches.contains(&"disable-background-networking".into()));
    }
}
