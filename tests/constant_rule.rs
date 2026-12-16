//! Every way to write a constant-like assignment, in every scope and mode, against the code that
//! `docs/rules.md` says it gets. The grid must hold each combination of the dimensions exactly once, so a
//! case cannot be left out by forgetting it.

use std::collections::BTreeSet;
use std::path::Path;

use gawain::config::{Mode, Rules};
use gawain::diagnostics::Code;
use gawain::presence::check_source;

const NAMES: [&str; 2] = ["PORT", "port"];
const ANNOTATIONS: [&str; 4] = ["", ": int", ": Final", ": Final[int]"];
const VALUES: [&str; 2] = ["8080", "load()"];

const SCOPES: [Scope; 3] = [Scope::Module, Scope::Class, Scope::Function];
const MODES: [Mode; 2] = [Mode::Obvious, Mode::Strict];

/// One row per statement. The columns follow `SCOPES` then `MODES`: module obvious, module strict, class
/// obvious, class strict, function obvious, function strict. `pass` means no diagnostic.
const EXPECTED: [(&str, [&str; 6]); 16] = [
    (
        "PORT = 8080",
        ["GW001", "GW001", "GW004", "GW004", "pass", "GW001"],
    ),
    (
        "PORT = load()",
        ["GW001", "GW001", "GW004", "GW004", "GW001", "GW001"],
    ),
    (
        "PORT: int = 8080",
        ["GW010", "GW010", "GW010", "GW010", "pass", "pass"],
    ),
    (
        "PORT: int = load()",
        ["GW010", "GW010", "GW010", "GW010", "pass", "pass"],
    ),
    (
        "PORT: Final = 8080",
        ["pass", "GW011", "pass", "GW011", "pass", "GW011"],
    ),
    (
        "PORT: Final = load()",
        ["GW011", "GW011", "GW011", "GW011", "GW011", "GW011"],
    ),
    (
        "PORT: Final[int] = 8080",
        ["pass", "pass", "pass", "pass", "pass", "pass"],
    ),
    (
        "PORT: Final[int] = load()",
        ["pass", "pass", "pass", "pass", "pass", "pass"],
    ),
    (
        "port = 8080",
        ["pass", "GW001", "pass", "GW004", "pass", "GW001"],
    ),
    (
        "port = load()",
        ["GW001", "GW001", "GW004", "GW004", "GW001", "GW001"],
    ),
    (
        "port: int = 8080",
        ["pass", "pass", "pass", "pass", "pass", "pass"],
    ),
    (
        "port: int = load()",
        ["pass", "pass", "pass", "pass", "pass", "pass"],
    ),
    (
        "port: Final = 8080",
        ["pass", "GW011", "pass", "GW011", "pass", "GW011"],
    ),
    (
        "port: Final = load()",
        ["GW011", "GW011", "GW011", "GW011", "GW011", "GW011"],
    ),
    (
        "port: Final[int] = 8080",
        ["pass", "pass", "pass", "pass", "pass", "pass"],
    ),
    (
        "port: Final[int] = load()",
        ["pass", "pass", "pass", "pass", "pass", "pass"],
    ),
];

#[derive(Debug, Clone, Copy)]
enum Scope {
    Module,
    Class,
    Function,
}

fn source(statement: &str, scope: Scope) -> String {
    let body = match scope {
        Scope::Module => statement.to_owned(),
        Scope::Class => format!("class C:\n    {statement}"),
        Scope::Function => format!("def f() -> None:\n    {statement}"),
    };
    format!("from typing import Final\n\n\n{body}\n")
}

fn reported(statement: &str, scope: Scope, rules: impl Into<Rules>) -> String {
    let codes: Vec<&str> = check_source(Path::new("case.py"), &source(statement, scope), rules)
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect();
    if codes.is_empty() {
        "pass".to_owned()
    } else {
        codes.join(" ")
    }
}

#[test]
fn the_grid_holds_every_combination_exactly_once() {
    let mut every = BTreeSet::new();
    for name in NAMES {
        for annotation in ANNOTATIONS {
            for value in VALUES {
                every.insert(format!("{name}{annotation} = {value}"));
            }
        }
    }
    let listed: Vec<String> = EXPECTED
        .iter()
        .map(|(statement, _)| (*statement).to_owned())
        .collect();
    let unique: BTreeSet<String> = listed.iter().cloned().collect();

    assert_eq!(unique.len(), listed.len(), "a statement is listed twice");
    let missing: Vec<&String> = every.difference(&unique).collect();
    let unknown: Vec<&String> = unique.difference(&every).collect();
    assert!(missing.is_empty(), "not in the grid: {missing:?}");
    assert!(
        unknown.is_empty(),
        "not a combination of the dimensions: {unknown:?}"
    );
}

#[test]
fn every_statement_gets_the_documented_code_in_every_scope_and_mode() {
    let mut wrong = Vec::new();
    for (statement, codes) in EXPECTED {
        let columns = SCOPES
            .iter()
            .flat_map(|scope| MODES.iter().map(move |mode| (*scope, *mode)));
        for ((scope, mode), expected) in columns.zip(codes) {
            let got = reported(statement, scope, mode);
            if got != expected {
                wrong.push(format!(
                    "{statement:<28} {scope:?} {mode:?}: expected {expected}, got {got}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

fn without_require_final(mode: Mode) -> Rules {
    Rules {
        mode,
        require_final: false,
    }
}

#[test]
fn without_require_final_a_port_is_judged_like_a_port_in_every_scope_and_mode() {
    let mut compared = 0;
    let mut wrong = Vec::new();
    for (statement, _) in EXPECTED {
        let Some(lower) = statement.strip_prefix("PORT") else {
            continue;
        };
        let lower = format!("port{lower}");
        for scope in SCOPES {
            for mode in MODES {
                let rules = without_require_final(mode);
                let upper_codes = reported(statement, scope, rules);
                let lower_codes = reported(&lower, scope, rules);
                compared += 1;
                if upper_codes != lower_codes {
                    wrong.push(format!(
                        "{statement:<28} {scope:?} {mode:?}: got {upper_codes}, as {lower:<24} got {lower_codes}"
                    ));
                }
            }
        }
    }
    assert_eq!(compared, 48);
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn without_require_final_an_obvious_module_port_passes() {
    let rules = without_require_final(Mode::Obvious);
    assert_eq!(reported("PORT = 8080", Scope::Module, rules), "pass");
    assert_eq!(reported("PORT: int = 8080", Scope::Module, rules), "pass");
    assert_eq!(
        reported("PORT: Final = load()", Scope::Module, rules),
        "GW011"
    );
}

#[test]
fn without_require_final_a_rebound_module_port_is_one_gw001_naming_the_rebinding() {
    let diagnostics = check_source(
        Path::new("case.py"),
        "PORT = 8080\nPORT = 9090\n",
        without_require_final(Mode::Obvious),
    );
    let found: Vec<(Code, &str)> = diagnostics
        .iter()
        .map(|diagnostic| (diagnostic.code, diagnostic.message.as_str()))
        .collect();
    assert_eq!(found.len(), 1, "found {found:?}");
    assert_eq!(found[0].0, Code::GW001);
    assert!(found[0].1.contains("line 2"), "message was: {}", found[0].1);
}

#[test]
fn without_require_final_an_inherited_class_constant_rebound_by_a_method_passes() {
    let diagnostics = check_source(
        Path::new("case.py"),
        "class Base:\n    LIMIT = 3\n\n\nclass Child(Base):\n    def set(self) -> None:\n        self.LIMIT = 4\n",
        without_require_final(Mode::Obvious),
    );
    assert!(diagnostics.is_empty(), "found {diagnostics:?}");
}

#[test]
fn without_require_final_a_gw010_suppression_silences_nothing() {
    let statement = "PORT: int = 8080  # gawain: ignore[GW010]";
    assert_eq!(reported(statement, Scope::Module, Mode::Obvious), "pass");
    let rules = without_require_final(Mode::Obvious);
    assert_eq!(reported(statement, Scope::Module, rules), "GW901");
}
