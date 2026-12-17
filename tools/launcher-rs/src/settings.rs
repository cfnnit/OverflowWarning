//! Launcher-only settings in %LOCALAPPDATA%\WSA-Next\launcher.json.
//! Keys are PascalCase; unknown keys are kept on save.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::i18n::Lang;
use crate::paths;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    /// Fork DLL folder. None = default (see paths::default_fork_dir).
    #[serde(rename = "ForkDllFolder", default, skip_serializing_if = "Option::is_none")]
    pub fork_dll_folder: Option<String>,
    /// 4-core cpuinfo (measured: battle fps 23.7 -> 39.0, 2026-12-17).
    #[serde(rename = "FourCores", default = "yes")]
    pub four_cores: bool,
    #[serde(rename = "AudioPriority", default = "yes")]
    pub audio_priority: bool,
    /// Picture behind the main view (path only; the file is not copied). None = default picture if present.
    #[serde(rename = "BackgroundImage", alias = "background_image", default, skip_serializing_if = "Option::is_none")]
    pub background_image: Option<String>,
    /// First-run step "Google Play 기기 등록" confirmed by the user (cannot be detected).
    #[serde(rename = "PlayRegistered", default)]
    pub play_registered: bool,
    /// The game was seen installed once (the check needs WSA running).
    #[serde(rename = "GameInstalledSeen", default)]
    pub game_seen: bool,
    /// UI language: "auto" (Korean if Windows is Korean, else English), "ko" or "en". Older files
    /// without the key load as auto.
    #[serde(rename = "Language", default)]
    pub language: Lang,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            fork_dll_folder: None,
            four_cores: true,
            audio_priority: true,
            background_image: None,
            play_registered: false,
            game_seen: false,
            language: Lang::Auto,
            extra: Map::new(),
        }
    }
}

impl Settings {
    pub fn load() -> Settings {
        let path = paths::launcher_json();
        let Ok(text) = std::fs::read_to_string(&path) else { return Settings::default() };
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let mut s: Settings = serde_json::from_str(text).unwrap_or_default();
        if s.fork_dll_folder.as_deref().is_some_and(|f| f.trim().is_empty()) {
            s.fork_dll_folder = None;
        }
        if s.background_image.as_deref().is_some_and(|f| f.trim().is_empty()) {
            s.background_image = None;
        }
        s
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = paths::launcher_json();
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_files_load_and_language_round_trips() {
        let old = r#"{"ForkDllFolder":"D:\\x","FourCores":false,"Other":1}"#;
        let s: Settings = serde_json::from_str(old).unwrap();
        assert_eq!(s.language, Lang::Auto);
        assert!(!s.four_cores);
        assert_eq!(s.extra.get("Other"), Some(&Value::from(1)));
        let mut s = s;
        s.language = Lang::En;
        let text = serde_json::to_string(&s).unwrap();
        assert!(text.contains("\"Language\":\"en\""), "{text}");
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back.language, Lang::En);
        assert!(!back.extra.contains_key("Language"));
        // an unknown value does not reset the other settings
        let odd: Settings = serde_json::from_str(r#"{"FourCores":false,"Language":"fr"}"#).unwrap();
        assert_eq!(odd.language, Lang::Auto);
        assert!(!odd.four_cores);
    }
}
