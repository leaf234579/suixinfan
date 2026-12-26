use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct UserConfig {
    pub shortcut_key: String,
    pub default_engine: String,
    pub default_source_lang: String,
    pub default_target_lang: String,
    pub use_artistic_font: bool,
    pub window_opacity: f64,
    pub dashboard_always_on_top: bool,
    pub result_window_always_on_top: bool,
    pub auto_start: bool,
    pub ocr_provider: String,
    pub dashboard_position: Option<Position>,
    pub dashboard_size: Option<Size>,
    pub dashboard_collapsed: bool,
    pub custom_ai_base_url: String,
    pub custom_ai_api_key: String,
    pub custom_ai_model: String,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            shortcut_key: "Ctrl+Shift+A".into(),
            default_engine: "google".into(),
            default_source_lang: "auto".into(),
            default_target_lang: "zh-CN".into(),
            use_artistic_font: true,
            window_opacity: 1.0,
            dashboard_always_on_top: true,
            result_window_always_on_top: false,
            auto_start: false,
            ocr_provider: "local".into(),
            dashboard_position: None,
            dashboard_size: None,
            dashboard_collapsed: false,
            custom_ai_base_url: "https://api.openai.com/v1".into(),
            custom_ai_api_key: String::new(),
            custom_ai_model: "gpt-4o-mini".into(),
        }
    }
}

pub fn load(path: &Path) -> UserConfig {
    let default = UserConfig::default();
    let Ok(text) = fs::read_to_string(path) else {
        return default;
    };
    let Ok(saved) = serde_json::from_str::<UserConfig>(&text) else {
        return default;
    };
    UserConfig {
        shortcut_key: if saved.shortcut_key.is_empty() {
            default.shortcut_key
        } else {
            saved.shortcut_key
        },
        ..saved
    }
}

pub fn save(path: &Path, cfg: &UserConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
    }
    let json = serde_json::to_string_pretty(cfg).map_err(|e| format!("序列化配置失败: {e}"))?;
    fs::write(path, json).map_err(|e| format!("写入配置失败: {e}"))
}
