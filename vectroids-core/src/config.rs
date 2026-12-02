//! User settings, loaded from a simple `key = value` file.
//!
//! A missing file means defaults; a broken file is reported while the game still
//! runs on defaults, never a panic. Only parsing and loading live here — the knobs
//! hook into the game as their features arrive (saucer behaviour in Phase 6,
//! the settings panel in Assignment 2).

use std::{error, fmt, fs, io, path::Path};

/// The config file's name, next to where the game is started.
pub const CONFIG_FILE: &str = "vectroids.cfg";

/// How tough the rocks are (and later, how busy the saucers).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    /// Code 1: slow rocks, rare saucers.
    Easy,
    /// Code 2: the classic balance.
    Normal,
    /// Code 3: fast rocks, busy saucers.
    Hard,
}

/// The error for difficulty codes outside 1–3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownDifficulty(pub u8);

impl fmt::Display for UnknownDifficulty {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "unknown difficulty code {} (expected 1-3)",
            self.0
        )
    }
}

impl error::Error for UnknownDifficulty {}

impl TryFrom<u8> for Difficulty {
    type Error = UnknownDifficulty;

    fn try_from(code: u8) -> Result<Self, Self::Error> {
        match code {
            1 => Ok(Self::Easy),
            2 => Ok(Self::Normal),
            3 => Ok(Self::Hard),
            _ => Err(UnknownDifficulty(code)),
        }
    }
}

/// Which colour set the front-ends draw with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColourTheme {
    /// The vector-arcade neon look.
    Neon,
}

/// The error for a theme name the game does not know.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownTheme(pub String);

impl fmt::Display for UnknownTheme {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "unknown colour theme {:?}", self.0)
    }
}

impl error::Error for UnknownTheme {}

impl TryFrom<&str> for ColourTheme {
    type Error = UnknownTheme;

    fn try_from(name: &str) -> Result<Self, Self::Error> {
        match name.trim().to_ascii_lowercase().as_str() {
            "neon" => Ok(Self::Neon),
            _ => Err(UnknownTheme(name.to_string())),
        }
    }
}

/// User settings from `vectroids.cfg`, with defaults for anything missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// Rock speed and later saucer frequency.
    pub difficulty: Difficulty,
    /// Whether the parallax starfield is drawn.
    pub starfield: bool,
    /// Which colour set the front-ends draw with.
    pub theme: ColourTheme,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            difficulty: Difficulty::Normal,
            starfield: true,
            theme: ColourTheme::Neon,
        }
    }
}

/// What went wrong while reading the config file.
#[derive(Debug)]
pub enum ConfigError {
    /// The file could not be read.
    Io(io::Error),
    /// A line has no `key = value` shape.
    BadLine {
        /// Which line (1-based).
        line: usize,
        /// The offending text.
        text: String,
    },
    /// A key the game does not know.
    UnknownKey(String),
    /// A value the game cannot interpret.
    BadValue {
        /// The setting's name.
        key: String,
        /// The setting's text.
        value: String,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "could not read the config: {error}"),
            Self::BadLine { line, text } => {
                write!(
                    formatter,
                    "config line {line} is not `key = value`: {text:?}"
                )
            }
            Self::UnknownKey(key) => {
                write!(formatter, "the config has no setting called {key:?}")
            }
            Self::BadValue { key, value } => {
                write!(
                    formatter,
                    "{key:?} got {value:?}, which is not a valid value"
                )
            }
        }
    }
}

impl error::Error for ConfigError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for ConfigError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl TryFrom<&str> for Config {
    type Error = ConfigError;

    /// Parses a whole `key = value` file. Blank lines and `#` comments are skipped,
    /// keys that are not mentioned keep their defaults, and later lines win.
    fn try_from(text: &str) -> Result<Self, Self::Error> {
        let mut config = Config::default();
        for (index, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let number = index + 1;
            let Some((key, value)) = raw.split_once('=') else {
                return Err(ConfigError::BadLine {
                    line: number,
                    text: raw.to_string(),
                });
            };
            let key = key.trim().to_ascii_lowercase();
            let value = value.trim().to_ascii_lowercase();
            match key.as_str() {
                "difficulty" => {
                    let code = value.parse::<u8>().map_err(|_| bad_value(&key, &value))?;
                    config.difficulty =
                        Difficulty::try_from(code).map_err(|_| bad_value(&key, &value))?;
                }
                "starfield" => {
                    config.starfield = parse_bool(&value).ok_or_else(|| bad_value(&key, &value))?;
                }
                "color_theme" => {
                    config.theme = ColourTheme::try_from(value.as_str())
                        .map_err(|_| bad_value(&key, &value))?;
                }
                _ => return Err(ConfigError::UnknownKey(key)),
            }
        }
        Ok(config)
    }
}

/// Reads and parses `path`, reporting every problem.
pub fn read(path: impl AsRef<Path>) -> Result<Config, ConfigError> {
    let text = fs::read_to_string(path)?;
    Config::try_from(text.as_str())
}

/// Loads the config from `path`.
///
/// Missing or unreadable files mean silent defaults; a file that exists but is
/// broken yields defaults plus the error, which the front-end shows on the title.
#[must_use]
pub fn load(path: impl AsRef<Path>) -> (Config, Option<ConfigError>) {
    match read(&path) {
        Ok(config) => (config, None),
        Err(ConfigError::Io(_)) => (Config::default(), None),
        Err(error) => (Config::default(), Some(error)),
    }
}

fn bad_value(key: &str, value: &str) -> ConfigError {
    ConfigError::BadValue {
        key: key.to_string(),
        value: value.to_string(),
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn difficulty_codes_one_to_three_map_to_the_tiers() {
        assert_eq!(Difficulty::try_from(1), Ok(Difficulty::Easy));
        assert_eq!(Difficulty::try_from(2), Ok(Difficulty::Normal));
        assert_eq!(Difficulty::try_from(3), Ok(Difficulty::Hard));
        assert_eq!(Difficulty::try_from(0), Err(UnknownDifficulty(0)));
        assert_eq!(Difficulty::try_from(4), Err(UnknownDifficulty(4)));

        let message = UnknownDifficulty(9).to_string();
        assert!(
            message.contains('9'),
            "message names the bad code: {message}"
        );
    }

    #[test]
    fn the_theme_accepts_only_the_neon_name() {
        assert_eq!(ColourTheme::try_from("neon"), Ok(ColourTheme::Neon));
        assert_eq!(ColourTheme::try_from("NEON"), Ok(ColourTheme::Neon));
        assert_eq!(ColourTheme::try_from(" neon "), Ok(ColourTheme::Neon));
        assert_eq!(
            ColourTheme::try_from("retro"),
            Err(UnknownTheme("retro".into()))
        );
    }

    #[test]
    fn a_valid_file_sets_every_setting_and_skips_comments() {
        let text = "# Vectroids settings

difficulty = 3
starfield = False
color_theme = NEON
";
        let config = Config::try_from(text).expect("valid settings");

        assert_eq!(
            config,
            Config {
                difficulty: Difficulty::Hard,
                starfield: false,
                theme: ColourTheme::Neon,
            }
        );
    }

    #[test]
    fn unmentioned_keys_keep_their_defaults() {
        let config = Config::try_from("difficulty = 1\n").expect("one setting");

        assert_eq!(
            config,
            Config {
                difficulty: Difficulty::Easy,
                starfield: true,
                theme: ColourTheme::Neon,
            }
        );
    }

    #[test]
    fn unknown_keys_are_reported() {
        let error = Config::try_from("starfield = true\ndificulty = 2\n").unwrap_err();

        assert!(matches!(error, ConfigError::UnknownKey(key) if key == "dificulty"));
    }

    #[test]
    fn bad_values_are_reported_per_line() {
        let too_fast = Config::try_from("difficulty = 9\n").unwrap_err();
        let unreadable = Config::try_from("starfield = maybe\n").unwrap_err();

        assert!(matches!(
            too_fast,
            ConfigError::BadValue { ref key, ref value } if key == "difficulty" && value == "9"
        ));
        assert!(matches!(
            unreadable,
            ConfigError::BadValue { ref key, ref value } if key == "starfield" && value == "maybe"
        ));
    }

    #[test]
    fn lines_without_equals_are_bad_lines() {
        let error = Config::try_from("# settings\nstarfield\n").unwrap_err();

        assert!(matches!(
            error,
            ConfigError::BadLine { line: 2, ref text } if text == "starfield"
        ));
    }
}
