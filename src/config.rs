use anyhow::{bail, Context, Result};
use directories::BaseDirs;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub dify_base_url: String,
    pub dify_api_key: String,
    pub hotkey_text: String,
    pub hotkey_snip: String,
    pub theme: ThemeMode,
    pub auto_start: bool,
    pub mock_mode: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            dify_base_url: "https://api.dify.ai/v1".to_string(),
            dify_api_key: String::new(),
            hotkey_text: "Ctrl+Alt+E".to_string(),
            hotkey_snip: "Ctrl+Alt+S".to_string(),
            theme: ThemeMode::Dark,
            auto_start: false,
            mock_mode: true,
        }
    }
}

pub fn config_path() -> PathBuf {
    if let Some(dirs) = BaseDirs::new() {
        dirs.config_dir().join("langkinh").join("config.toml")
    } else {
        PathBuf::from("langkinh_config.toml")
    }
}

pub fn log_path() -> PathBuf {
    if let Some(dirs) = BaseDirs::new() {
        dirs.config_dir().join("langkinh").join("langkinh.log")
    } else {
        PathBuf::from("langkinh.log")
    }
}

static LOG_LOCK: Mutex<()> = Mutex::new(());

pub fn init_log() {
    let path = log_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _guard = LOG_LOCK.lock().ok();
    let _ = fs::write(&path, "");
    drop(_guard);
    log_line("[startup] Lăng Kính initialized");
}

pub fn log_line(msg: &str) {
    let _guard = LOG_LOCK.lock().ok();
    let path = log_path();
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "[{}] {}", secs, msg);
    }
}

impl AppConfig {
    pub fn load() -> Self {
        let path = config_path();
        match fs::read_to_string(&path) {
            Ok(raw) => toml::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Không thể tạo thư mục cấu hình: {}", parent.display()))?;
        }
        let encoded = toml::to_string_pretty(self).context("Lỗi serialize cấu hình TOML")?;
        fs::write(&path, encoded)
            .with_context(|| format!("Không thể ghi file cấu hình: {}", path.display()))?;
        Ok(())
    }
}

pub fn parse_hotkey(spec: &str) -> Result<HotKey> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        bail!("Phím tắt không được để trống");
    }

    let parts: Vec<&str> = trimmed
        .split('+')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        bail!("Phím tắt không hợp lệ: '{}'", spec);
    }

    let mut mods = Modifiers::empty();
    let mut key_code: Option<Code> = None;

    for (idx, part) in parts.iter().enumerate() {
        let upper = part.to_ascii_uppercase();
        let is_last = idx + 1 == parts.len();
        match upper.as_str() {
            "CTRL" | "CONTROL" if !is_last => mods |= Modifiers::CONTROL,
            "ALT" if !is_last => mods |= Modifiers::ALT,
            "SHIFT" if !is_last => mods |= Modifiers::SHIFT,
            "SUPER" | "WIN" | "META" if !is_last => mods |= Modifiers::SUPER,
            _ if is_last => {
                key_code = Some(parse_key_code(&upper)?);
            }
            _ => bail!("Phím modifier không hợp lệ: '{}'", part),
        }
    }

    let code = key_code.ok_or_else(|| anyhow::anyhow!("Thiếu phím chính trong '{}'", spec))?;
    if mods.is_empty() {
        bail!("Phím tắt toàn cục cần ít nhất 1 phím bổ trợ (Ctrl, Alt, Shift hoặc Win)");
    }
    Ok(HotKey::new(Some(mods), code))
}

fn parse_key_code(upper: &str) -> Result<Code> {
    let code = match upper {
        "A" => Code::KeyA,
        "B" => Code::KeyB,
        "C" => Code::KeyC,
        "D" => Code::KeyD,
        "E" => Code::KeyE,
        "F" => Code::KeyF,
        "G" => Code::KeyG,
        "H" => Code::KeyH,
        "I" => Code::KeyI,
        "J" => Code::KeyJ,
        "K" => Code::KeyK,
        "L" => Code::KeyL,
        "M" => Code::KeyM,
        "N" => Code::KeyN,
        "O" => Code::KeyO,
        "P" => Code::KeyP,
        "Q" => Code::KeyQ,
        "R" => Code::KeyR,
        "S" => Code::KeyS,
        "T" => Code::KeyT,
        "U" => Code::KeyU,
        "V" => Code::KeyV,
        "W" => Code::KeyW,
        "X" => Code::KeyX,
        "Y" => Code::KeyY,
        "Z" => Code::KeyZ,
        "0" => Code::Digit0,
        "1" => Code::Digit1,
        "2" => Code::Digit2,
        "3" => Code::Digit3,
        "4" => Code::Digit4,
        "5" => Code::Digit5,
        "6" => Code::Digit6,
        "7" => Code::Digit7,
        "8" => Code::Digit8,
        "9" => Code::Digit9,
        "F1" => Code::F1,
        "F2" => Code::F2,
        "F3" => Code::F3,
        "F4" => Code::F4,
        "F5" => Code::F5,
        "F6" => Code::F6,
        "F7" => Code::F7,
        "F8" => Code::F8,
        "F9" => Code::F9,
        "F10" => Code::F10,
        "F11" => Code::F11,
        "F12" => Code::F12,
        "SPACE" => Code::Space,
        _ => bail!("Không hỗ trợ phím '{}'", upper),
    };
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_roundtrip_preserves_fields() {
        let cfg = AppConfig {
            dify_base_url: "https://dify.example.com/v1".to_string(),
            dify_api_key: "app-secret-123".to_string(),
            hotkey_text: "Ctrl+Shift+E".to_string(),
            hotkey_snip: "Alt+Shift+S".to_string(),
            theme: ThemeMode::Light,
            auto_start: true,
            mock_mode: false,
        };
        let s = toml::to_string_pretty(&cfg).unwrap();
        let decoded: AppConfig = toml::from_str(&s).unwrap();
        assert_eq!(decoded.dify_base_url, cfg.dify_base_url);
        assert_eq!(decoded.dify_api_key, cfg.dify_api_key);
        assert_eq!(decoded.hotkey_text, cfg.hotkey_text);
        assert_eq!(decoded.hotkey_snip, cfg.hotkey_snip);
        assert_eq!(decoded.theme, ThemeMode::Light);
        assert!(decoded.auto_start);
        assert!(!decoded.mock_mode);
    }

    #[test]
    fn parse_valid_hotkeys() {
        assert!(parse_hotkey("Ctrl+Alt+E").is_ok());
        assert!(parse_hotkey("ctrl + shift + space").is_ok());
        assert!(parse_hotkey("Win+Alt+F2").is_ok());
    }

    #[test]
    fn reject_invalid_hotkeys() {
        assert!(parse_hotkey("").is_err());
        assert!(parse_hotkey("E").is_err());
        assert!(parse_hotkey("Ctrl+UnknownKey").is_err());
        assert!(parse_hotkey("Foo+E").is_err());
    }
}
