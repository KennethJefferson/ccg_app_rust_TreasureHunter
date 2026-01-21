use anyhow::Result;
use serde::Deserialize;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Deserialize, Default)]
pub struct Config {
    #[serde(default)]
    pub completion_chime: Option<String>,
}

impl Config {
    pub fn load() -> Result<Self> {
        // Try executable directory first
        if let Ok(exe_path) = std::env::current_exe() {
            if let Some(exe_dir) = exe_path.parent() {
                let config_path = exe_dir.join("config.json");
                if config_path.exists() {
                    if let Ok(config) = Self::load_from_path(&config_path) {
                        return Ok(config);
                    }
                }
            }
        }

        // Try current directory
        let config_path = Path::new("config.json");
        if config_path.exists() {
            return Self::load_from_path(config_path);
        }

        // Return empty config if no file found
        Ok(Config::default())
    }

    fn load_from_path(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let config: Config = serde_json::from_str(&content)?;
        Ok(config)
    }

    pub fn play_completion_chime(&self) {
        if let Some(ref chime_path) = self.completion_chime {
            if !Path::new(chime_path).exists() {
                eprintln!("Warning: completion chime file not found: {}", chime_path);
                return;
            }

            let path = chime_path.clone();

            // Play audio asynchronously (don't wait for completion)
            std::thread::spawn(move || {
                let result = if cfg!(target_os = "windows") {
                    // Use PowerShell to play audio on Windows
                    Command::new("powershell")
                        .args([
                            "-c",
                            &format!("(New-Object Media.SoundPlayer '{}').PlaySync();", path),
                        ])
                        .output()
                } else if cfg!(target_os = "macos") {
                    // Use afplay on macOS
                    Command::new("afplay").arg(&path).output()
                } else {
                    // Try common Linux audio players
                    if which_exists("paplay") {
                        Command::new("paplay").arg(&path).output()
                    } else if which_exists("aplay") {
                        Command::new("aplay").arg(&path).output()
                    } else {
                        return;
                    }
                };

                if let Err(e) = result {
                    eprintln!("Warning: failed to play completion chime: {}", e);
                }
            });
        }
    }
}

fn which_exists(cmd: &str) -> bool {
    Command::new("which")
        .arg(cmd)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}
