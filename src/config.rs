//! `~/.config/glyphwm/config`: `key = value` lines, `#` starts a comment. Anything missing keeps its default.

use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub terminal: String,
    pub files: String,
    pub browser: String,
    pub lock: String,
    pub keyboard: String,
    pub cursor: String,
    pub cursor_size: u32,
    /// set for every program that is started
    pub env: Vec<(String, String)>,
    /// commands run once at login
    pub start: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            terminal: "kitty".into(),
            files: "dolphin".into(),
            browser: "chromium".into(),
            lock: "hyprlock".into(),
            keyboard: "us".into(),
            cursor: "Chibi-Chisa-BLZ-x-VSThemesORG".into(),
            cursor_size: 48,
            // what fcitx needs for apps that don't speak Wayland's own input method protocol
            env: [("XMODIFIERS", "@im=fcitx"), ("QT_IM_MODULE", "fcitx"), ("SDL_IM_MODULE", "fcitx"), ("GLFW_IM_MODULE", "ibus"), ("QT_QPA_PLATFORMTHEME", "qt6ct")]
                .map(|(k, v)| (k.into(), v.into())).into(),
            start: vec!["fcitx5 -d".into()],
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let dir = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
        });
        match std::fs::read_to_string(dir.join("glyphwm/config")) {
            Ok(text) => Self::parse(&text),
            Err(_) => Self::default(),
        }
    }

    fn parse(text: &str) -> Self {
        let mut config = Self::default();
        let mut start = Vec::new();
        let mut has_start = false;
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let Some((key, value)) = line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) else {
                tracing::warn!("config: no '=' in {line:?}");
                continue;
            };
            match key {
                "terminal" => config.terminal = value.into(),
                "files" => config.files = value.into(),
                "browser" => config.browser = value.into(),
                "lock" => config.lock = value.into(),
                "keyboard" => config.keyboard = value.into(),
                "cursor" => config.cursor = value.into(),
                "cursor_size" => match value.parse() {
                    Ok(size @ 8..=256) => config.cursor_size = size,
                    _ => tracing::warn!("config: cursor_size must be 8 to 256, got {value:?}"),
                },
                // `env = NAME=value`, on top of the usual ones
                "env" => match value.split_once('=') {
                    Some((name, value)) if !name.trim().is_empty() => {
                        config.env.retain(|(k, _)| k != name.trim());
                        config.env.push((name.trim().into(), value.trim().into()));
                    }
                    _ => tracing::warn!("config: env needs NAME=value, got {value:?}"),
                },
                // an empty `start =` means nothing starts
                "start" => {
                    has_start = true;
                    if !value.is_empty() {
                        start.push(value.into());
                    }
                }
                _ => tracing::warn!("config: unknown key {key:?}"),
            }
        }
        if has_start {
            config.start = start;
        }
        config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_survives_nonsense() {
        assert_eq!(Config::parse(""), Config::default());
        let c = Config::parse("# hi\nterminal = foot -e x=1\nstart = a\nstart = b --c\ncursor_size = 9000\nwhat\nnope = 1\n");
        assert_eq!(c.terminal, "foot -e x=1");
        assert_eq!(c.start, ["a", "b --c"]);
        assert_eq!(c.cursor_size, 48);
        assert!(Config::parse("start =").start.is_empty());
        let env = Config::parse("env = QT_IM_MODULE = x=y\nenv = A=\nenv = =").env;
        assert!(env.contains(&("QT_IM_MODULE".into(), "x=y".into())) && env.contains(&("A".into(), "".into())));
        assert_eq!(env.len(), Config::default().env.len() + 1);
    }
}
