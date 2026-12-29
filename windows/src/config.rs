use std::fs;
use std::path::{Path, PathBuf};

/// Persistent user preferences saved to %LOCALAPPDATA%\DockTip\preferences.txt
/// (simple key=value format, zero external dependencies).
#[derive(Clone, Debug, PartialEq)]
pub struct AppConfig {
    pub style_id: String,
    pub size_scale: f32,
    pub sounds: bool,
    pub frame_cache: bool,
    pub autostart: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            style_id: "marmalade".to_string(),
            size_scale: 0.62,
            sounds: true,
            frame_cache: true,
            autostart: false,
        }
    }
}

impl AppConfig {
    pub fn data_dir() -> PathBuf {
        if let Ok(dir) = std::env::var("DOCKTIP_DIR") {
            return PathBuf::from(dir);
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local).join("DockTip");
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(".config").join("docktip");
        }
        PathBuf::from(".")
    }

    pub fn config_path() -> PathBuf {
        Self::data_dir().join("preferences.txt")
    }

    pub fn load_default() -> Self {
        Self::load_from(&Self::config_path())
    }

    pub fn save_default(&self) {
        let _ = self.save_to(&Self::config_path());
    }

    pub fn load_from(path: &Path) -> Self {
        let mut cfg = Self::default();
        let Ok(text) = fs::read_to_string(path) else {
            return cfg;
        };
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let k = k.trim();
                let v = v.trim();
                match k {
                    "style" if !v.is_empty() => cfg.style_id = v.to_string(),
                    "size" => {
                        if let Ok(s) = v.parse::<f32>() {
                            if (0.35..=1.2).contains(&s) {
                                cfg.size_scale = s;
                            }
                        }
                    }
                    "sounds" => cfg.sounds = v == "1" || v.eq_ignore_ascii_case("true"),
                    "frame_cache" => cfg.frame_cache = v == "1" || v.eq_ignore_ascii_case("true"),
                    "autostart" => cfg.autostart = v == "1" || v.eq_ignore_ascii_case("true"),
                    _ => {}
                }
            }
        }
        cfg
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let body = format!(
            "# DockTip preferences\nstyle={}\nsize={:.2}\nsounds={}\nframe_cache={}\nautostart={}\n",
            self.style_id,
            self.size_scale,
            if self.sounds { 1 } else { 0 },
            if self.frame_cache { 1 } else { 0 },
            if self.autostart { 1 } else { 0 },
        );
        fs::write(path, body)
    }
}
