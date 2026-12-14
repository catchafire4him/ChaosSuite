use crate::core::paths;
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleToggles {
    #[serde(default = "default_true")]
    pub clip: bool,
    #[serde(default = "default_true")]
    pub snip: bool,
    #[serde(default = "default_true")]
    pub voice: bool,
    #[serde(default = "default_true")]
    pub net: bool,
}

fn default_true() -> bool {
    true
}

impl Default for ModuleToggles {
    fn default() -> Self {
        Self {
            clip: true,
            snip: true,
            voice: true,
            net: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuiteSettings {
    #[serde(default)]
    pub modules: ModuleToggles,
    /// "system" | "dark" | "light"
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default)]
    pub launch_at_startup: bool,
    #[serde(default)]
    pub onboarding_complete: bool,
    #[serde(default)]
    pub import_dismissed: bool,
}

fn default_theme() -> String {
    "system".to_string()
}

impl Default for SuiteSettings {
    fn default() -> Self {
        Self {
            modules: ModuleToggles::default(),
            theme: default_theme(),
            launch_at_startup: false,
            onboarding_complete: false,
            import_dismissed: false,
        }
    }
}

impl SuiteSettings {
    pub fn load() -> Self {
        let path = paths::suite_settings_path();
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(paths::suite_settings_path(), json).map_err(|e| e.to_string())
    }
}
