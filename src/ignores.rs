//! The `ignore` and `per-file-ignores` settings: which codes are off for a file.

use std::path::{Path, PathBuf};

use crate::config::{Config, IgnoredCode};
use crate::diagnostics::Code;
use crate::discovery::location;

/// The codes that the settings turn off, in every file or in the files under a path.
#[derive(Debug, Default)]
pub struct Ignores {
    everywhere: Vec<IgnoredCode>,
    under: Vec<(PathBuf, Vec<IgnoredCode>)>,
}

impl Ignores {
    pub fn new(config: &Config) -> Self {
        let under = config
            .per_file_ignores
            .iter()
            .map(|(entry, codes)| (location(Path::new(entry)), codes.clone()))
            .collect();
        Self {
            everywhere: config.ignore.clone(),
            under,
        }
    }

    /// Whether the settings turn `code` off in `file`.
    pub fn covers(&self, file: &Path, code: Code) -> bool {
        let code = IgnoredCode(code);
        if self.everywhere.contains(&code) {
            return true;
        }
        let mut entries = self
            .under
            .iter()
            .filter(|(_, codes)| codes.contains(&code))
            .peekable();
        if entries.peek().is_none() {
            return false;
        }
        let file = location(file);
        entries.any(|(entry, _)| file.starts_with(entry))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::Ignores;
    use crate::config::Config;
    use crate::diagnostics::Code;

    fn ignores(settings: &str) -> Ignores {
        let config: Config = toml::from_str(settings).expect("valid settings");
        Ignores::new(&config)
    }

    #[test]
    fn b1_ignored_code_is_off_in_every_file_and_others_stay_on() {
        let ignores = ignores("ignore = [\"GW020\"]");
        assert!(ignores.covers(Path::new("src/a.py"), Code::GW020));
        assert!(!ignores.covers(Path::new("src/a.py"), Code::GW001));
    }

    #[test]
    fn b2_directory_entry_turns_the_code_off_under_it_only() {
        let ignores = ignores("[per-file-ignores]\n\"tests\" = [\"GW001\"]");
        assert!(ignores.covers(Path::new("tests/test_a.py"), Code::GW001));
        assert!(ignores.covers(Path::new("tests/unit/test_b.py"), Code::GW001));
        assert!(!ignores.covers(Path::new("src/a.py"), Code::GW001));
    }

    #[test]
    fn b3_entry_matches_whole_components() {
        let ignores = ignores("[per-file-ignores]\n\"tests\" = [\"GW001\"]");
        assert!(!ignores.covers(Path::new("tests_extra/a.py"), Code::GW001));
    }

    #[test]
    fn b4_file_entry_turns_the_code_off_in_that_file_only() {
        let ignores = ignores("[per-file-ignores]\n\"src/app.py\" = [\"GW001\"]");
        assert!(ignores.covers(Path::new("src/app.py"), Code::GW001));
        assert!(!ignores.covers(Path::new("src/apps.py"), Code::GW001));
    }

    #[test]
    fn b5_dotted_and_absolute_spellings_of_a_file_match() {
        let ignores = ignores("[per-file-ignores]\n\"tests\" = [\"GW001\"]");
        let absolute = std::env::current_dir()
            .expect("the working directory is readable")
            .join("tests/a.py");
        assert!(ignores.covers(Path::new("./tests/a.py"), Code::GW001));
        assert!(ignores.covers(&absolute, Code::GW001));
    }

    #[test]
    fn b5_dotted_entry_matches_a_plain_path() {
        let ignores = ignores("[per-file-ignores]\n\"./tests\" = [\"GW001\"]");
        assert!(ignores.covers(Path::new("tests/a.py"), Code::GW001));
    }

    #[test]
    fn b6_every_entry_that_holds_the_file_applies() {
        let ignores =
            ignores("[per-file-ignores]\n\"tests\" = [\"GW001\"]\n\"tests/unit\" = [\"GW010\"]");
        assert!(ignores.covers(Path::new("tests/unit/a.py"), Code::GW001));
        assert!(ignores.covers(Path::new("tests/unit/a.py"), Code::GW010));
    }

    #[test]
    fn b9_without_settings_every_code_is_on() {
        let ignores = ignores("");
        for code in [Code::GW001, Code::GW010, Code::GW020] {
            assert!(!ignores.covers(Path::new("src/a.py"), code));
        }
    }
}
