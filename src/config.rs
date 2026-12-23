use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::diagnostics::Code;

/// How the presence phase judges a first binding whose value is obvious, such as `count = 0`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// An obvious first binding needs no annotation. See docs/rules.md for the rules.
    #[default]
    Obvious,
    /// Every first binding needs an annotation.
    Strict,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum TypeChecker {
    /// Astral's ty, installed with `gawain[ty]`.
    #[default]
    Ty,
    /// Meta's pyrefly, installed with `gawain[pyrefly]`.
    Pyrefly,
}

impl TypeChecker {
    /// The checker's name, as the user writes it and as reports print it: `ty` or `pyrefly`.
    pub fn name(self) -> &'static str {
        match self {
            TypeChecker::Ty => "ty",
            TypeChecker::Pyrefly => "pyrefly",
        }
    }
}

/// What the presence phase asks of a name, from the settings and the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    pub mode: Mode,
    /// Whether a constant, an UPPER_CASE name at module or class level, needs `Final`. When it does not, it is
    /// judged as any other name.
    pub require_final: bool,
}

/// The rules of a mode with the default settings: constants need `Final`.
impl From<Mode> for Rules {
    fn from(mode: Mode) -> Self {
        Self {
            mode,
            require_final: true,
        }
    }
}

/// A code that a setting turns off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(try_from = "String")]
pub struct IgnoredCode(pub Code);

impl TryFrom<String> for IgnoredCode {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        match Code::parse_silenceable(&text) {
            Some(code) => Ok(Self(code)),
            None if Code::parse(&text).is_some() => Err(format!("'{text}' cannot be ignored")),
            None => Err(format!("unknown code '{text}'")),
        }
    }
}

/// Settings from the `[tool.gawain]` table of `pyproject.toml`. A key that is not a setting is an error, so
/// a misspelt key cannot be ignored without notice.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Path prefixes, relative to the working directory, whose files are skipped when walking directories.
    pub exclude: Vec<String>,
    pub mode: Mode,
    pub checker: TypeChecker,
    /// Whether a constant, an UPPER_CASE name at module or class level, needs `Final`.
    #[serde(rename = "require-final")]
    pub require_final: bool,
    /// Codes that are off in every file.
    pub ignore: Vec<IgnoredCode>,
    /// Codes that are off under a path, which is a prefix as in `exclude`.
    #[serde(rename = "per-file-ignores")]
    pub per_file_ignores: BTreeMap<String, Vec<IgnoredCode>>,
    /// The file of recorded problems, relative to the working directory. There is no default name.
    pub baseline: Option<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            exclude: Vec::new(),
            mode: Mode::default(),
            checker: TypeChecker::default(),
            require_final: true,
            ignore: Vec::new(),
            per_file_ignores: BTreeMap::new(),
            baseline: None,
        }
    }
}

#[derive(Deserialize)]
struct PyProject {
    tool: Option<Tool>,
}

#[derive(Deserialize)]
struct Tool {
    gawain: Option<Config>,
}

/// The configuration file exists but cannot be read or parsed. The text starts with the file path.
#[derive(Debug)]
pub struct ConfigError {
    message: String,
}

impl ConfigError {
    fn new(path: &Path, cause: impl fmt::Display) -> Self {
        Self {
            message: format!("{}: {cause}", path.display()),
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ConfigError {}

const FILE_NAME: &str = "pyproject.toml";

/// Reads `[tool.gawain]` from `./pyproject.toml`. A missing file or a missing section gives the default config.
pub fn load() -> Result<Config, ConfigError> {
    load_from(Path::new(FILE_NAME))
}

fn load_from(path: &Path) -> Result<Config, ConfigError> {
    let Some(text) = read_if_present(path)? else {
        return Ok(Config::default());
    };
    let project: PyProject =
        toml::from_str(&text).map_err(|error| ConfigError::new(path, error))?;
    Ok(project
        .tool
        .and_then(|tool| tool.gawain)
        .unwrap_or_default())
}

/// The text of the file at `path`, or `None` when there is no such file. Any other read failure is an error.
fn read_if_present(path: &Path) -> Result<Option<String>, ConfigError> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ConfigError::new(path, error)),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Config, Mode, TypeChecker, load_from};

    #[test]
    fn empty_settings_require_final() {
        let config: Config = toml::from_str("").expect("empty settings are valid");
        assert!(config.require_final);
    }

    #[test]
    fn missing_file_requires_final() {
        let config =
            load_from(Path::new("no-such-dir/pyproject.toml")).expect("a missing file is valid");
        assert!(config.require_final);
    }

    #[test]
    fn require_final_key_turns_the_constant_rule_off_and_keeps_the_mode() {
        let config: Config =
            toml::from_str("require-final = false").expect("require-final is a setting");
        assert!(!config.require_final);
        assert_eq!(config.mode, Mode::Obvious);
    }

    #[test]
    fn underscored_require_final_key_is_an_error() {
        let error = toml::from_str::<Config>("require_final = false")
            .expect_err("only the kebab-case key is a setting");
        assert!(
            error.to_string().contains("require_final"),
            "error was: {error}"
        );
    }

    #[test]
    fn checker_key_selects_pyrefly() {
        let config: Config = toml::from_str("checker = \"pyrefly\"").expect("valid settings");
        assert_eq!(config.checker, TypeChecker::Pyrefly);
    }

    #[test]
    fn missing_checker_key_selects_ty() {
        let config: Config = toml::from_str("").expect("empty settings are valid");
        assert_eq!(config.checker, TypeChecker::Ty);
    }

    #[test]
    fn unknown_checker_is_an_error() {
        let error =
            toml::from_str::<Config>("checker = \"mypy\"").expect_err("mypy is not a checker");
        assert!(error.to_string().contains("mypy"), "error was: {error}");
    }

    #[test]
    fn b7_unknown_ignored_code_is_an_error() {
        let error =
            toml::from_str::<Config>("ignore = [\"GW999\"]").expect_err("GW999 is not a code");
        assert!(
            error.to_string().contains("unknown code 'GW999'"),
            "error was: {error}"
        );
    }

    #[test]
    fn b8_code_that_cannot_be_ignored_is_an_error_in_either_setting() {
        for code in ["GW000", "GW900", "GW901"] {
            for settings in [
                format!("ignore = [\"{code}\"]"),
                format!("[per-file-ignores]\n\"tests\" = [\"{code}\"]"),
            ] {
                let error =
                    toml::from_str::<Config>(&settings).expect_err("the code cannot be ignored");
                assert!(
                    error
                        .to_string()
                        .contains(&format!("'{code}' cannot be ignored")),
                    "error was: {error}"
                );
            }
        }
    }

    #[test]
    fn checker_names_are_ty_and_pyrefly() {
        assert_eq!(TypeChecker::Ty.name(), "ty");
        assert_eq!(TypeChecker::Pyrefly.name(), "pyrefly");
    }
}
