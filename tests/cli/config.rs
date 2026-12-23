use std::fs;
use std::process::Output;

use crate::common::*;

fn check_project(name: &str, config: &str, source: &str, args: &[&str]) -> Output {
    let dir = temp_dir_with(
        name,
        &[
            ("pyproject.toml", config.as_bytes()),
            ("case.py", source.as_bytes()),
        ],
    );
    let output = check_case_in(&dir, args);
    fs::remove_dir_all(&dir).expect("temp directory is removable");
    output
}

#[test]
fn check_without_paths_is_a_usage_error() {
    gawain().arg("check").assert().code(2);
}

#[test]
fn unknown_checker_on_the_command_line_is_a_usage_error() {
    let output = gawain()
        .args(["check", "--checker", "mypy"])
        .arg(FULLY_ANNOTATED)
        .output()
        .expect("gawain runs");

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("mypy"), "stderr was: {stderr}");
}

#[test]
fn config_checker_pyrefly_without_pyrefly_is_a_usage_error() {
    let dir = temp_dir_with(
        "config-pyrefly",
        &[
            ("pyproject.toml", b"[tool.gawain]\nchecker = \"pyrefly\"\n"),
            ("case.py", b"y: int = 1\n"),
        ],
    );
    let empty = unique_temp_path("no-pyrefly");
    fs::create_dir_all(&empty).expect("temp directory is creatable");
    let output = gawain()
        .current_dir(&dir)
        .env("PATH", &empty)
        .args(["check", "case.py"])
        .output()
        .expect("gawain runs");
    fs::remove_dir_all(&dir).expect("temp directory is removable");
    fs::remove_dir_all(&empty).expect("temp directory is removable");

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(PYREFLY_NOT_FOUND), "stderr was: {stderr}");
}

#[test]
fn config_checker_that_is_unknown_is_a_usage_error() {
    let dir = temp_dir_with(
        "config-mypy",
        &[
            ("pyproject.toml", b"[tool.gawain]\nchecker = \"mypy\"\n"),
            ("case.py", b"y: int = 1\n"),
        ],
    );
    let output = gawain()
        .current_dir(&dir)
        .args(["check", "case.py"])
        .output()
        .expect("gawain runs");
    fs::remove_dir_all(&dir).expect("temp directory is removable");

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("mypy"), "stderr was: {stderr}");
}

#[test]
fn invalid_pyproject_in_the_working_directory_is_a_usage_error() {
    let dir = unique_temp_path("bad-config");
    fs::create_dir_all(&dir).expect("temp directory is creatable");
    fs::write(dir.join("pyproject.toml"), "[tool.gawain\n").expect("temp file is writable");
    let path = temp_python_file("y: int = 1\n");
    let output = gawain()
        .current_dir(&dir)
        .arg("check")
        .arg(&path)
        .output()
        .expect("gawain runs");
    fs::remove_file(&path).expect("temp file is removable");
    fs::remove_dir_all(&dir).expect("temp directory is removable");

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("gawain: pyproject.toml:"),
        "stderr was: {stderr}"
    );
}

#[test]
fn working_directory_without_a_pyproject_uses_the_default_config() {
    let dir = unique_temp_path("no-config");
    fs::create_dir_all(&dir).expect("temp directory is creatable");
    let path = temp_python_file("y: int = 1\n");
    let output = gawain()
        .current_dir(&dir)
        .args(["check", "--no-types"])
        .arg(&path)
        .output()
        .expect("gawain runs");
    fs::remove_file(&path).expect("temp file is removable");
    fs::remove_dir_all(&dir).expect("temp directory is removable");

    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(stdout.trim_end(), "All checks passed (presence).");
}

#[test]
fn pyproject_that_cannot_be_read_is_a_usage_error() {
    let dir = unique_temp_path("config-is-a-directory");
    fs::create_dir_all(dir.join("pyproject.toml")).expect("temp directory is creatable");
    let path = temp_python_file("y: int = 1\n");
    let output = gawain()
        .current_dir(&dir)
        .args(["check", "--no-types"])
        .arg(&path)
        .output()
        .expect("gawain runs");
    fs::remove_file(&path).expect("temp file is removable");
    fs::remove_dir_all(&dir).expect("temp directory is removable");

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.starts_with("gawain: pyproject.toml: "),
        "stderr was: {stderr}"
    );
}

#[test]
fn misspelled_key_in_tool_gawain_is_a_usage_error() {
    let dir = temp_tree(
        "config-typo",
        &[
            ("pyproject.toml", "[tool.gawain]\nexlcude = [\"tests\"]\n"),
            ("ok.py", "y: int = 1\n"),
        ],
    );
    let output = gawain()
        .current_dir(&dir)
        .args(["check", "--no-types", "ok.py"])
        .output()
        .expect("gawain runs");
    fs::remove_dir_all(&dir).expect("temp directory is removable");

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("exlcude"), "stderr was: {stderr}");
}

// `ulimit -v` is enforced on Linux only.
#[cfg(target_os = "linux")]
#[test]
fn gawain_that_cannot_start_its_thread_exits_2_with_a_message() {
    // A 100 MB address-space limit cannot hold the 256 MiB stack that gawain asks for its thread.
    let path = temp_python_file("y: int = 1\n");
    let output = std::process::Command::new("sh")
        .arg("-c")
        .arg("ulimit -v 102400 && exec \"$0\" check --no-types \"$1\"")
        .arg(env!("CARGO_BIN_EXE_gawain"))
        .arg(&path)
        .output()
        .expect("sh runs");
    fs::remove_file(&path).expect("temp file is removable");

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.starts_with("gawain: cannot start: "),
        "stderr was: {stderr}"
    );
}

#[test]
fn mode_strict_in_the_config_switches_the_default() {
    let dir = temp_dir_with(
        "config-strict",
        &[
            ("pyproject.toml", b"[tool.gawain]\nmode = \"strict\"\n"),
            ("case.py", b"count = 0\n"),
        ],
    );
    let output = check_case_in(&dir, &[]);
    fs::remove_dir_all(&dir).expect("temp directory is removable");

    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("GW001 variable 'count'"),
        "stdout was: {stdout}"
    );
}

#[test]
fn mode_flag_overrides_the_config_in_both_directions() {
    let strict = temp_dir_with(
        "override-strict",
        &[
            ("pyproject.toml", b"[tool.gawain]\nmode = \"strict\"\n"),
            ("case.py", b"count = 0\n"),
        ],
    );
    let obvious = temp_dir_with(
        "override-obvious",
        &[
            ("pyproject.toml", b"[tool.gawain]\nmode = \"obvious\"\n"),
            ("case.py", b"count = 0\n"),
        ],
    );
    let relaxed = check_case_in(&strict, &["--mode", "obvious"]);
    let demanding = check_case_in(&obvious, &["--mode", "strict"]);
    fs::remove_dir_all(&strict).expect("temp directory is removable");
    fs::remove_dir_all(&obvious).expect("temp directory is removable");

    assert_eq!(relaxed.status.code(), Some(0));
    assert_eq!(demanding.status.code(), Some(1));
}

#[test]
fn unknown_mode_is_a_usage_error_in_the_flag_and_in_the_config() {
    let flag_dir = temp_dir_with("bad-flag", &[("case.py", b"count = 0\n")]);
    let flag = check_case_in(&flag_dir, &["--mode", "fancy"]);
    let config_dir = temp_dir_with(
        "bad-config-mode",
        &[
            ("pyproject.toml", b"[tool.gawain]\nmode = \"fancy\"\n"),
            ("case.py", b"count = 0\n"),
        ],
    );
    let config = check_case_in(&config_dir, &[]);
    fs::remove_dir_all(&flag_dir).expect("temp directory is removable");
    fs::remove_dir_all(&config_dir).expect("temp directory is removable");

    assert_eq!(flag.status.code(), Some(2));
    assert_eq!(config.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&config.stderr);
    assert!(stderr.contains("pyproject.toml"), "stderr was: {stderr}");
    assert!(stderr.contains("fancy"), "stderr was: {stderr}");
}

#[test]
fn require_final_false_in_the_config_accepts_a_plain_constant() {
    let output = check_project(
        "require-final-off",
        "[tool.gawain]\nrequire-final = false\n",
        "PORT = 8080\n",
        &[],
    );

    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn constant_without_final_is_reported_when_require_final_is_not_set() {
    let output = check_project("require-final-default", "", "PORT = 8080\n", &[]);

    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("GW001"), "stdout was: {stdout}");
}

#[test]
fn require_final_false_accepts_an_annotated_constant() {
    let output = check_project(
        "require-final-annotated",
        "[tool.gawain]\nrequire-final = false\n",
        "PORT: int = 8080\n",
        &[],
    );

    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn require_final_false_still_applies_strict_mode_to_a_plain_constant() {
    let output = check_project(
        "require-final-strict",
        "[tool.gawain]\nrequire-final = false\n",
        "PORT = 8080\n",
        &["--mode", "strict"],
    );

    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("GW001"), "stdout was: {stdout}");
}

#[test]
fn require_final_that_is_not_a_boolean_is_a_usage_error() {
    let output = check_project(
        "require-final-text",
        "[tool.gawain]\nrequire-final = \"no\"\n",
        "PORT = 8080\n",
        &[],
    );

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("pyproject.toml"), "stderr was: {stderr}");
}

/// Runs `gawain check <args>` in a temp tree of `files`, and returns the exit code and stdout.
fn check_tree(name: &str, files: &[(&str, &str)], args: &[&str]) -> (Option<i32>, String) {
    let dir = temp_tree(name, files);
    let output = gawain()
        .current_dir(&dir)
        .arg("check")
        .args(args)
        .output()
        .expect("gawain runs");
    fs::remove_dir_all(&dir).expect("temp directory is removable");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
    )
}

const TESTS_IGNORE_GW001: &str = "[tool.gawain.per-file-ignores]\n\"tests\" = [\"GW001\"]\n";

#[test]
fn b10_a_code_in_ignore_is_not_reported() {
    let (code, stdout) = check_tree(
        "ignore-any",
        &[
            ("pyproject.toml", "[tool.gawain]\nignore = [\"GW020\"]\n"),
            ("case.py", "from typing import Any\n\nvalue: Any = load()\n"),
        ],
        &["--no-types", "."],
    );

    assert_eq!(stdout, "All checks passed (presence).\n");
    assert_eq!(code, Some(0));
}

#[test]
fn b11_per_file_ignores_turn_a_code_off_only_under_its_path() {
    let (code, stdout) = check_tree(
        "per-file-scope",
        &[
            ("pyproject.toml", TESTS_IGNORE_GW001),
            ("tests/a.py", "total = compute()\n"),
            ("src/a.py", "total = compute()\n"),
        ],
        &["--no-types", "."],
    );

    assert_eq!(
        stdout,
        "[presence]\n./src/a.py:1:1  GW001 variable 'total' has no type annotation\n\n\
         1 error (presence). Type check skipped until presence errors are fixed.\n"
    );
    assert_eq!(code, Some(1));
}

#[test]
fn b12_per_file_ignores_apply_to_a_file_named_on_the_command_line() {
    let (code, stdout) = check_tree(
        "per-file-named",
        &[
            ("pyproject.toml", TESTS_IGNORE_GW001),
            ("tests/a.py", "total = compute()\n"),
        ],
        &["--no-types", "tests/a.py"],
    );

    assert_eq!(stdout, "All checks passed (presence).\n");
    assert_eq!(code, Some(0));
}

#[test]
fn per_file_ignores_do_not_reach_a_file_named_through_their_path() {
    let (code, stdout) = check_tree(
        "per-file-through",
        &[
            ("pyproject.toml", TESTS_IGNORE_GW001),
            ("tests/a.py", "total = compute()\n"),
            ("src/a.py", "total = compute()\n"),
        ],
        &["--no-types", "tests/../src/a.py"],
    );

    assert_eq!(
        stdout,
        "[presence]\ntests/../src/a.py:1:1  GW001 variable 'total' has no type annotation\n\n\
         1 error (presence). Type check skipped until presence errors are fixed.\n"
    );
    assert_eq!(code, Some(1));
}

#[test]
fn per_file_ignores_apply_to_a_path_that_goes_through_a_parent_directory() {
    let (code, stdout) = check_tree(
        "per-file-parent",
        &[
            ("pyproject.toml", TESTS_IGNORE_GW001),
            ("tests/a.py", "total = compute()\n"),
            ("src/b.py", "size: int = 1\n"),
        ],
        &["--no-types", "src/../tests"],
    );

    assert_eq!(stdout, "All checks passed (presence).\n");
    assert_eq!(code, Some(0));
}

/// Checks `path` in a tree that holds `tests/a.py`, with one GW001, and `link`, which points to `target`.
#[cfg(unix)]
fn check_linked(name: &str, settings: &str, link: &str, target: &str, path: &str) -> String {
    let dir = temp_tree(
        name,
        &[
            ("pyproject.toml", settings),
            ("tests/a.py", "total = compute()\n"),
        ],
    );
    std::os::unix::fs::symlink(target, dir.join(link)).expect("the link is creatable");
    let output = gawain()
        .current_dir(&dir)
        .args(["check", "--no-types", path])
        .output()
        .expect("gawain runs");
    fs::remove_dir_all(&dir).expect("temp directory is removable");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[cfg(unix)]
#[test]
fn per_file_ignores_apply_through_a_link_to_the_directory() {
    let stdout = check_linked(
        "per-file-link",
        TESTS_IGNORE_GW001,
        "alias",
        "tests",
        "alias/a.py",
    );

    assert_eq!(stdout, "All checks passed (presence).\n");
}

#[cfg(unix)]
#[test]
fn per_file_ignores_accept_a_link_to_a_directory_as_the_path() {
    let stdout = check_linked(
        "per-file-link-entry",
        "[tool.gawain.per-file-ignores]\n\"alias\" = [\"GW001\"]\n",
        "alias",
        "tests",
        "tests/a.py",
    );

    assert_eq!(stdout, "All checks passed (presence).\n");
}

#[cfg(unix)]
#[test]
fn per_file_ignores_judge_a_link_to_a_file_by_the_place_of_the_link() {
    let stdout = check_linked(
        "per-file-link-file",
        TESTS_IGNORE_GW001,
        "link.py",
        "tests/a.py",
        "link.py",
    );

    assert_eq!(
        stdout,
        "[presence]\nlink.py:1:1  GW001 variable 'total' has no type annotation\n\n\
         1 error (presence). Type check skipped until presence errors are fixed.\n"
    );
}

#[test]
fn b13_a_suppression_of_an_ignored_code_is_reported_as_unused() {
    let (code, stdout) = check_tree(
        "ignore-suppressed",
        &[
            ("pyproject.toml", "[tool.gawain]\nignore = [\"GW020\"]\n"),
            (
                "case.py",
                "from typing import Any\n\nvalue: Any = load()  # gawain: ignore[GW020]\n",
            ),
        ],
        &["--no-types", "case.py"],
    );

    assert_eq!(
        stdout,
        "[presence]\ncase.py:3:22  GW901 unused suppression 'GW020'\n\n\
         1 error (presence). Type check skipped until presence errors are fixed.\n"
    );
    assert_eq!(code, Some(1));
}

#[cfg(unix)]
#[test]
fn b14_the_types_phase_runs_when_every_presence_problem_is_ignored() {
    let type_error = r#"[{"check_name":"invalid-assignment","description":"invalid-assignment: bad type","severity":"major","location":{"path":"x.py","positions":{"begin":{"line":1,"column":5},"end":{"line":1,"column":6}}}}]"#;
    let ty = fake_ty_dir(&format!("echo '{type_error}'\nexit 1"));
    let dir = temp_tree(
        "ignore-types",
        &[
            ("pyproject.toml", "[tool.gawain]\nignore = [\"GW001\"]\n"),
            ("case.py", "total = compute()\n"),
        ],
    );
    let output = gawain()
        .current_dir(&dir)
        .env("PATH", path_only(&ty))
        .args(["check", "case.py"])
        .output()
        .expect("gawain runs");
    fs::remove_dir_all(&dir).expect("temp directory is removable");
    fs::remove_dir_all(&ty).expect("temp directory is removable");

    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "[types]\nx.py:1:5  ty[invalid-assignment] bad type\n\n1 error (types).\n"
    );
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn b15_an_unknown_code_in_ignore_is_a_usage_error() {
    let output = check_project(
        "ignore-unknown",
        "[tool.gawain]\nignore = [\"GW999\"]\n",
        "total: int = 1\n",
        &[],
    );

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("unknown code 'GW999'"),
        "stderr was: {stderr}"
    );
}
