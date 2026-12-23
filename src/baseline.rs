//! The `baseline` setting: the annotation problems a project already has, which the check lets pass.

use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::{MAIN_SEPARATOR, Path};

use serde::{Deserialize, Serialize};

use crate::config::IgnoredCode;
use crate::diagnostics::{Code, Diagnostic};
use crate::discovery::location;

/// How many diagnostics of each code every file had when the baseline was written.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Baseline {
    files: BTreeMap<String, BTreeMap<IgnoredCode, usize>>,
}

impl Baseline {
    /// Counts the diagnostics that may be silenced. The others are left out.
    pub fn of(diagnostics: &[Diagnostic]) -> Self {
        let cwd = location(Path::new("."));
        let mut baseline = Self::default();
        for diagnostic in diagnostics {
            let Some(code) = silenceable(diagnostic.code) else {
                continue;
            };
            let codes = baseline
                .files
                .entry(key(&diagnostic.path, &cwd))
                .or_default();
            *codes.entry(code).or_default() += 1;
        }
        baseline
    }

    /// The error is one line that starts with the path.
    pub fn read(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => failure(
                path,
                "not found; run gawain check with --write-baseline to create it",
            ),
            _ => failure(path, error),
        })?;
        serde_json::from_str(&text).map_err(|error| failure(path, error))
    }

    /// Replaces the whole file, which stays as it was when the new text cannot be written to the end. The error is one
    /// line that starts with the path.
    pub fn write(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|error| failure(path, error))?;
        let unfinished = path.with_added_extension("tmp");
        std::fs::write(&unfinished, json + "\n")
            .and_then(|()| std::fs::rename(&unfinished, path))
            .map_err(|error| failure(path, error))
    }

    /// Drops the diagnostics of every file and code that has no more of them than were recorded.
    pub fn drop_recorded(&self, diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
        let cwd = location(Path::new("."));
        let found = Self::of(&diagnostics);
        diagnostics
            .into_iter()
            .filter(|diagnostic| {
                let file = key(&diagnostic.path, &cwd);
                silenceable(diagnostic.code)
                    .is_none_or(|code| found.count(&file, code) > self.count(&file, code))
            })
            .collect()
    }

    fn count(&self, file: &str, code: IgnoredCode) -> usize {
        self.files
            .get(file)
            .and_then(|codes| codes.get(&code))
            .copied()
            .unwrap_or_default()
    }
}

/// The size of the baseline, such as `3 problems in 1 file`.
impl fmt::Display for Baseline {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let problems: usize = self.files.values().flat_map(BTreeMap::values).sum();
        let files = self.files.len();
        let problem_noun = if problems == 1 { "problem" } else { "problems" };
        let file_noun = if files == 1 { "file" } else { "files" };
        write!(f, "{problems} {problem_noun} in {files} {file_noun}")
    }
}

fn silenceable(code: Code) -> Option<IgnoredCode> {
    Code::parse_silenceable(code.as_str()).map(IgnoredCode)
}

/// The name of a file in the baseline, relative to `cwd` and the same on every system. A file outside `cwd` keeps the
/// path it was given, because its absolute path differs from one machine to another.
fn key(path: &Path, cwd: &Path) -> String {
    location(path)
        .strip_prefix(cwd)
        .unwrap_or(path)
        .to_string_lossy()
        .replace(MAIN_SEPARATOR, "/")
}

fn failure(path: &Path, cause: impl fmt::Display) -> String {
    format!("{}: {cause}", path.display())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::Baseline;
    use crate::diagnostics::{Code, Diagnostic};

    fn at(path: &str, code: Code) -> Diagnostic {
        Diagnostic {
            path: PathBuf::from(path),
            line: 1,
            col: 1,
            code,
            message: String::new(),
        }
    }

    fn recorded_twice() -> Baseline {
        Baseline::of(&[at("src/a.py", Code::GW001), at("src/a.py", Code::GW001)])
    }

    #[test]
    fn b20_a_written_baseline_holds_the_counts_and_reads_back() {
        let baseline = Baseline::of(&[
            at("src/b.py", Code::GW004),
            at("src/a.py", Code::GW020),
            at("src/a.py", Code::GW001),
            at("src/a.py", Code::GW001),
        ]);
        let path = std::env::temp_dir().join(format!("gawain-b20-{}.json", std::process::id()));

        baseline.write(&path).expect("baseline is writable");
        let text = std::fs::read_to_string(&path).expect("baseline was written");
        let read = Baseline::read(&path);
        std::fs::remove_file(&path).expect("temp file is removable");

        assert_eq!(
            text,
            "{\n  \"src/a.py\": {\n    \"GW001\": 2,\n    \"GW020\": 1\n  },\n  \
             \"src/b.py\": {\n    \"GW004\": 1\n  }\n}\n"
        );
        assert_eq!(baseline.to_string(), "4 problems in 2 files");
        assert_eq!(read, Ok(baseline));
    }

    #[test]
    fn b21_no_more_than_the_recorded_count_is_dropped() {
        for found in [1, 2] {
            let diagnostics = vec![at("src/a.py", Code::GW001); found];

            assert_eq!(recorded_twice().drop_recorded(diagnostics), Vec::new());
        }
    }

    #[test]
    fn b22_more_than_the_recorded_count_are_all_kept() {
        let diagnostics = vec![at("src/a.py", Code::GW001); 3];

        assert_eq!(
            recorded_twice().drop_recorded(diagnostics.clone()),
            diagnostics
        );
    }

    #[test]
    fn b23_another_code_or_another_file_is_kept() {
        let diagnostics = vec![at("src/a.py", Code::GW002), at("src/b.py", Code::GW001)];

        assert_eq!(
            recorded_twice().drop_recorded(diagnostics.clone()),
            diagnostics
        );
    }

    #[test]
    fn b24_codes_that_cannot_be_silenced_are_not_recorded() {
        let baseline = Baseline::of(&[
            at("src/a.py", Code::GW000),
            at("src/a.py", Code::GW901),
            at("src/a.py", Code::GW001),
        ]);

        assert_eq!(baseline.to_string(), "1 problem in 1 file");
    }

    #[test]
    fn b25_a_dot_in_the_path_does_not_hide_a_recorded_file() {
        let diagnostics = vec![at("./src/a.py", Code::GW001)];

        assert_eq!(recorded_twice().drop_recorded(diagnostics), Vec::new());
    }
}
