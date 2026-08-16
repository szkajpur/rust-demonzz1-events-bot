use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    #[serde(rename = "TWITCH_USERNAME")]
    pub twitch_username: String,
    #[serde(rename = "TWITCH_OAUTH")]
    pub twitch_oauth: String,
    #[serde(rename = "TWITCH_CHANNEL")]
    pub twitch_channel: String,
    #[serde(rename = "COMMAND_PREFIX")]
    pub command_prefix: String,
    #[serde(rename = "STATUS_COMMAND")]
    pub status_command: String,
    #[serde(rename = "CONNECT_MESSAGE")]
    pub connect_message: String,
    #[serde(rename = "BOSS_BOT_NAME")]
    pub boss_bot_name: String,
    #[serde(rename = "HEIST_AMOUNT")]
    pub heist_amount: u32,
    #[serde(rename = "BAND_ON_PERMA")]
    pub band_on_perma: bool,
}

impl Config {
    pub fn load(path: &Path) -> Result<Config, String> {
        let content = fs::read_to_string(path)
            .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
        let config: Config =
            toml::from_str(&content).map_err(|e| format!("Invalid {}: {e}", path.display()))?;
        config.validate()?;
        Ok(config)
    }

    fn validate(&self) -> Result<(), String> {
        let required: [(&str, &str); 7] = [
            ("TWITCH_USERNAME", &self.twitch_username),
            ("TWITCH_OAUTH", &self.twitch_oauth),
            ("TWITCH_CHANNEL", &self.twitch_channel),
            ("COMMAND_PREFIX", &self.command_prefix),
            ("STATUS_COMMAND", &self.status_command),
            ("CONNECT_MESSAGE", &self.connect_message),
            ("BOSS_BOT_NAME", &self.boss_bot_name),
        ];

        let missing: Vec<&str> = required
            .iter()
            .filter(|(_, value)| value.is_empty())
            .map(|(name, _)| *name)
            .collect();

        if !missing.is_empty() {
            return Err(format!(
                "Missing required config variables: {}",
                missing.join(", ")
            ));
        }

        Ok(())
    }
}

/// Rewrites the `HEIST_AMOUNT` line in the config file on disk, appending it if it isn't
/// present yet, so the value persists across restarts. Mirrors `!ustaw`'s live rewrite.
pub fn persist_heist_amount(path: &Path, new_value: u32) -> Result<(), String> {
    let content = fs::read_to_string(path)
        .map_err(|e| format!("Could not read {}: {e}", path.display()))?;

    let mut updated = false;
    let mut lines: Vec<String> = content
        .lines()
        .map(|line| {
            let key = line.split('=').next().unwrap_or("").trim();
            if key == "HEIST_AMOUNT" {
                updated = true;
                format!("HEIST_AMOUNT = {new_value}")
            } else {
                line.to_string()
            }
        })
        .collect();

    if !updated {
        lines.push(format!("HEIST_AMOUNT = {new_value}"));
    }

    fs::write(path, lines.join("\n") + "\n")
        .map_err(|e| format!("Could not write {}: {e}", path.display()))
}

pub fn default_config_path() -> PathBuf {
    PathBuf::from("config.toml")
}

#[cfg(test)]
mod smoke_tests {
    use super::*;

    #[test]
    fn example_config_parses_and_validates() {
        let example = std::path::Path::new("config.toml.example");
        let content = fs::read_to_string(example).unwrap();
        // TWITCH_OAUTH is intentionally blank in the example, so fill it in for validation.
        let content = content.replace("TWITCH_OAUTH = \"\"", "TWITCH_OAUTH = \"abc123\"");
        let cfg: Config = toml::from_str(&content).unwrap();
        cfg.validate().unwrap();
        assert_eq!(cfg.heist_amount, 1000);
        assert!(cfg.band_on_perma);
    }

    #[test]
    fn persist_heist_amount_rewrites_existing_line() {
        let dir = std::env::temp_dir().join(format!("bot-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        fs::write(&path, "TWITCH_CHANNEL = \"demonzz1\"\nHEIST_AMOUNT = 1000\nBAND_ON_PERMA = true\n").unwrap();

        persist_heist_amount(&path, 2500).unwrap();
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains("HEIST_AMOUNT = 2500"));
        assert!(!content.contains("HEIST_AMOUNT = 1000"));
        assert!(content.contains("TWITCH_CHANNEL"));

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn persist_heist_amount_appends_when_missing() {
        let dir = std::env::temp_dir().join(format!("bot-test-append-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        fs::write(&path, "TWITCH_CHANNEL = \"demonzz1\"\n").unwrap();

        persist_heist_amount(&path, 42).unwrap();
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains("HEIST_AMOUNT = 42"));

        fs::remove_dir_all(&dir).unwrap();
    }
}
