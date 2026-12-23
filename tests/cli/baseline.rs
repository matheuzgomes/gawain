use std::fs;
use std::path::Path;
use std::process::Output;

use crate::common::*;

const CONFIG: &str = "[tool.gawain]\nbaseline = \"gawain-baseline.json\"\n";
const FILE: &str = "gawain-baseline.json";
const TWO_MISSING: &str = "first = compute()\nsecond = compute()\n";
const TWO_RECORDED: &str = "{\n  \"case.py\": {\n    \"GW001\": 2\n  }\n}\n";

/// Runs `gawain check <args>` in `dir` with no type checker on PATH, so a types phase would fail the run.
fn check_in(dir: &Path, args: &[&str]) -> Output {
    gawain()
        .current_dir(dir)
        .env("PATH", dir)
        .arg("check")
        .args(args)
        .output()
        .expect("gawain runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn b26_a_written_baseline_makes_the_next_check_pass() {
    let dir = temp_tree(
        "baseline-write",
        &[("pyproject.toml", CONFIG), ("case.py", TWO_MISSING)],
    );

    let written = check_in(&dir, &["--write-baseline", "."]);
    let next = check_in(&dir, &["--no-types", "."]);
    fs::remove_dir_all(&dir).expect("temp directory is removable");

    assert_eq!(
        text(&written.stderr),
        "gawain: wrote 2 problems in 1 file to gawain-baseline.json\n"
    );
    assert_eq!(written.status.code(), Some(0));
    assert_eq!(text(&next.stdout), "All checks passed (presence).\n");
    assert_eq!(next.status.code(), Some(0));
}

#[test]
fn b27_one_problem_more_than_recorded_reports_them_all() {
    let dir = temp_tree(
        "baseline-grown",
        &[("pyproject.toml", CONFIG), ("case.py", TWO_MISSING)],
    );
    check_in(&dir, &["--write-baseline", "."]);
    fs::write(
        dir.join("case.py"),
        format!("{TWO_MISSING}third = compute()\n"),
    )
    .expect("temp file is writable");

    let output = check_in(&dir, &["--no-types", "case.py"]);
    fs::remove_dir_all(&dir).expect("temp directory is removable");

    assert_eq!(
        text(&output.stdout),
        "[presence]\n\
         case.py:1:1  GW001 variable 'first' has no type annotation\n\
         case.py:2:1  GW001 variable 'second' has no type annotation\n\
         case.py:3:1  GW001 variable 'third' has no type annotation\n\n\
         3 errors (presence). Type check skipped until presence errors are fixed.\n"
    );
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn a_recorded_file_is_found_through_another_spelling_of_its_path() {
    let dir = temp_tree(
        "baseline-spelling",
        &[
            ("pyproject.toml", CONFIG),
            ("app/case.py", TWO_MISSING),
            ("lib/case.py", "size: int = 1\n"),
        ],
    );
    check_in(&dir, &["--write-baseline", "."]);

    let output = check_in(&dir, &["--no-types", "lib/../app"]);
    fs::remove_dir_all(&dir).expect("temp directory is removable");

    assert_eq!(text(&output.stdout), "All checks passed (presence).\n");
}

#[test]
fn a_file_outside_the_working_directory_is_recorded_as_it_is_named() {
    let dir = temp_tree(
        "baseline-outside",
        &[
            ("project/pyproject.toml", CONFIG),
            ("lib/case.py", TWO_MISSING),
        ],
    );
    let project = dir.join("project");

    check_in(&project, &["--write-baseline", "../lib"]);
    let written = fs::read_to_string(project.join(FILE));
    fs::remove_dir_all(&dir).expect("temp directory is removable");

    assert_eq!(
        written.expect("baseline was written"),
        "{\n  \"../lib/case.py\": {\n    \"GW001\": 2\n  }\n}\n"
    );
}

#[cfg(unix)]
#[test]
fn b28_the_types_phase_runs_when_only_recorded_problems_are_left() {
    let type_error = r#"[{"check_name":"invalid-assignment","description":"invalid-assignment: bad type","severity":"major","location":{"path":"x.py","positions":{"begin":{"line":1,"column":5},"end":{"line":1,"column":6}}}}]"#;
    let ty = fake_ty_dir(&format!("echo '{type_error}'\nexit 1"));
    let dir = temp_tree(
        "baseline-types",
        &[("pyproject.toml", CONFIG), ("case.py", TWO_MISSING)],
    );
    check_in(&dir, &["--write-baseline", "."]);

    let output = gawain()
        .current_dir(&dir)
        .env("PATH", path_only(&ty))
        .args(["check", "."])
        .output()
        .expect("gawain runs");
    fs::remove_dir_all(&dir).expect("temp directory is removable");
    fs::remove_dir_all(&ty).expect("temp directory is removable");

    assert_eq!(
        text(&output.stdout),
        "[types]\nx.py:1:5  ty[invalid-assignment] bad type\n\n1 error (types).\n"
    );
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn b29_writing_without_a_baseline_setting_is_a_usage_error() {
    let dir = temp_tree("baseline-unset", &[("case.py", TWO_MISSING)]);

    let output = check_in(&dir, &["--write-baseline", "."]);
    fs::remove_dir_all(&dir).expect("temp directory is removable");

    assert_eq!(
        text(&output.stderr),
        "gawain: --write-baseline needs a file; set baseline in [tool.gawain]\n"
    );
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn b30_a_baseline_setting_without_its_file_is_a_usage_error() {
    let dir = temp_tree(
        "baseline-absent",
        &[("pyproject.toml", CONFIG), ("case.py", TWO_MISSING)],
    );

    let output = check_in(&dir, &["--no-types", "."]);
    fs::remove_dir_all(&dir).expect("temp directory is removable");

    assert_eq!(
        text(&output.stderr),
        "gawain: gawain-baseline.json: not found; run gawain check with --write-baseline to create it\n"
    );
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn b31_a_baseline_that_cannot_be_parsed_is_a_usage_error() {
    for contents in [r#"{"a.py": {"GW000": 1}}"#, "not json"] {
        let dir = temp_tree(
            "baseline-bad",
            &[
                ("pyproject.toml", CONFIG),
                ("case.py", TWO_MISSING),
                (FILE, contents),
            ],
        );

        let output = check_in(&dir, &["--no-types", "."]);
        fs::remove_dir_all(&dir).expect("temp directory is removable");

        let stderr = text(&output.stderr);
        assert!(
            stderr.starts_with("gawain: gawain-baseline.json: "),
            "stderr was: {stderr}"
        );
        assert_eq!(output.status.code(), Some(2));
    }
}

#[test]
fn a_baseline_that_cannot_be_written_is_a_usage_error() {
    let dir = temp_tree(
        "baseline-unwritable",
        &[
            (
                "pyproject.toml",
                "[tool.gawain]\nbaseline = \"missing/base.json\"\n",
            ),
            ("case.py", TWO_MISSING),
        ],
    );

    let output = check_in(&dir, &["--write-baseline", "."]);
    fs::remove_dir_all(&dir).expect("temp directory is removable");

    let stderr = text(&output.stderr);
    assert!(
        stderr.starts_with("gawain: missing/base.json: "),
        "stderr was: {stderr}"
    );
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn b32_a_syntax_error_is_reported_while_writing() {
    let dir = temp_tree(
        "baseline-syntax",
        &[("pyproject.toml", CONFIG), ("case.py", "def (:\n")],
    );

    let output = check_in(&dir, &["--write-baseline", "case.py"]);
    fs::remove_dir_all(&dir).expect("temp directory is removable");

    let stdout = text(&output.stdout);
    assert!(stdout.contains("GW000"), "stdout was: {stdout}");
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn a_problem_that_cannot_be_recorded_leaves_the_file_as_it_was() {
    let dir = temp_tree(
        "baseline-kept",
        &[
            ("pyproject.toml", CONFIG),
            ("case.py", TWO_MISSING),
            ("other.py", "size: int = 1\n"),
        ],
    );
    check_in(&dir, &["--write-baseline", "."]);
    fs::write(dir.join("case.py"), "def (:\n").expect("temp file is writable");

    let output = check_in(&dir, &["--write-baseline", "."]);
    let kept = fs::read_to_string(dir.join(FILE));
    fs::remove_dir_all(&dir).expect("temp directory is removable");

    assert_eq!(
        text(&output.stderr),
        "gawain: gawain-baseline.json was not written, because the problems reported here cannot be recorded\n"
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(kept.expect("the baseline is still there"), TWO_RECORDED);
}

#[test]
fn paths_without_a_python_file_leave_the_file_as_it_was() {
    let dir = temp_tree(
        "baseline-no-python",
        &[
            ("pyproject.toml", CONFIG),
            ("case.py", TWO_MISSING),
            ("docs/index.md", "# Docs\n"),
        ],
    );
    check_in(&dir, &["--write-baseline", "."]);

    let output = check_in(&dir, &["--write-baseline", "docs"]);
    let kept = fs::read_to_string(dir.join(FILE));
    fs::remove_dir_all(&dir).expect("temp directory is removable");

    assert_eq!(
        text(&output.stderr),
        "gawain: no Python files found in the given paths\n"
    );
    assert_eq!(kept.expect("the baseline is still there"), TWO_RECORDED);
}

/// A second name of the old file keeps the old text only when the new text never went into that file.
#[test]
fn a_new_baseline_does_not_write_over_the_old_file() {
    let dir = temp_tree(
        "baseline-replaced",
        &[("pyproject.toml", CONFIG), ("case.py", TWO_MISSING)],
    );
    check_in(&dir, &["--write-baseline", "."]);
    fs::hard_link(dir.join(FILE), dir.join("old.json")).expect("the link is creatable");
    fs::write(dir.join("case.py"), "first = compute()\n").expect("temp file is writable");

    check_in(&dir, &["--write-baseline", "."]);
    let old = fs::read_to_string(dir.join("old.json"));
    let new = fs::read_to_string(dir.join(FILE));
    fs::remove_dir_all(&dir).expect("temp directory is removable");

    assert_eq!(old.expect("the old file is readable"), TWO_RECORDED);
    assert_eq!(
        new.expect("the baseline is readable"),
        "{\n  \"case.py\": {\n    \"GW001\": 1\n  }\n}\n"
    );
}
