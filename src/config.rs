use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_RECENT_FILES: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeId {
    ObsidianInk,
    WarmPaper,
    NordicSlate,
    GruvboxWarm,
}

impl Default for ThemeId {
    fn default() -> Self {
        Self::ObsidianInk
    }
}

impl ThemeId {
    pub fn label(self) -> &'static str {
        match self {
            ThemeId::ObsidianInk => "Obsidian Ink",
            ThemeId::WarmPaper => "Warm Paper",
            ThemeId::NordicSlate => "Nordic Slate",
            ThemeId::GruvboxWarm => "Gruvbox Warm",
        }
    }

    pub fn next(self) -> Self {
        match self {
            ThemeId::ObsidianInk => ThemeId::WarmPaper,
            ThemeId::WarmPaper => ThemeId::NordicSlate,
            ThemeId::NordicSlate => ThemeId::GruvboxWarm,
            ThemeId::GruvboxWarm => ThemeId::ObsidianInk,
        }
    }

    pub fn from_cli(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "dark" | "obsidian" | "obsidian-ink" => Some(Self::ObsidianInk),
            "light" | "paper" | "warm-paper" => Some(Self::WarmPaper),
            "nord" | "nordic" | "nordic-slate" => Some(Self::NordicSlate),
            "gruvbox" | "gruvbox-warm" => Some(Self::GruvboxWarm),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub theme: ThemeId,
    pub font_size: f32,
    pub word_wrap: bool,
    pub show_line_numbers: bool,
    pub show_hidden_files: bool,
    pub sidebar_width: f32,
    pub recent_files: Vec<PathBuf>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeId::ObsidianInk,
            font_size: 13.5,
            word_wrap: false,
            show_line_numbers: true,
            show_hidden_files: false,
            sidebar_width: 240.0,
            recent_files: Vec::new(),
        }
    }
}

impl AppConfig {
    pub fn config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|dir| dir.join("dog").join("config.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(&path) else {
            return Self::default();
        };
        let mut cfg: Self = serde_json::from_str(&raw).unwrap_or_default();
        cfg.font_size = cfg.font_size.clamp(9.0, 32.0);
        cfg.sidebar_width = cfg.sidebar_width.clamp(160.0, 520.0);
        cfg.recent_files.retain(|p| p.exists());
        cfg
    }

    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }

    pub fn record_recent(&mut self, path: &Path) {
        let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        self.recent_files.retain(|p| p != &canonical);
        self.recent_files.insert(0, canonical);
        self.recent_files.truncate(MAX_RECENT_FILES);
        self.save();
    }
}
