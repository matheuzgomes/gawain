# Configuration

How gawain finds files, what it prints, its exit codes, `[tool.gawain]`, the choice of type checker and the
pre-commit hook.

## Usage

```sh
gawain check PATHS... [--no-types] [--format text|json] [--mode obvious|strict] [--checker ty|pyrefly]
```

- `PATHS` are Python files or directories. A directory is walked, and `.gitignore` is honoured. The walk
  skips hidden directories and installed packages: any directory with a `pyvenv.cfg` (a virtual
  environment, whatever its name) and any `site-packages` or `__pypackages__` directory. A path
  named here is always checked, even when `exclude` lists it (see [Configuration](#configuration)) or it
  is a virtual environment.
  A symbolic link to a Python file that the walk finds is checked under the link's own path. A symbolic
  link to a directory is not followed, and a link that points to nothing gives a GW000. A file reached
  by more than one path is checked once, under the first path in sorted order.
- `--no-types` skips the types phase.
- `--format json` prints one object with a `checker` name, a `presence` array and a `types` array. `checker`
  and `types` are `null` when the types phase did not run. In `types`, each diagnostic has a `severity` of
  `error` or `warning`.
- `--mode` chooses the mode of the presence phase, see [Modes](rules.md#modes). It overrides `mode` in the config.
- `--checker` chooses the type checker of the types phase, see
  [Choosing the type checker](#choosing-the-type-checker). It overrides `checker` in the config.

When the paths hold no Python file, gawain prints `gawain: no Python files found in the given paths` to
stderr and exits 0, unless a path could not be read.

Exit codes:

- `0`: nothing reported, or the type checker reported only warnings.
- `1`: a presence diagnostic, or an error from the type checker.
- `2`: a usage error, an unreadable config, an unknown key in `[tool.gawain]`, an unknown mode or checker (in
  the command line or in the config), a code that cannot be ignored, or a type checker that cannot run.

## Configuration

Set `exclude`, `mode`, `checker`, `require-final`, `ignore` and `per-file-ignores` in `pyproject.toml`:

```toml
[tool.gawain]
exclude = ["tests/fixtures"]
mode = "obvious"
checker = "ty"
require-final = true
ignore = ["GW020"]

[tool.gawain.per-file-ignores]
"tests" = ["GW001"]
```

The paths are relative to the working directory. `exclude` applies to paths found by walking a directory.
A path named on the command line, file or directory, is always checked. So `gawain check .` skips
`tests/fixtures`, while `gawain check tests/fixtures` checks it.

`mode` is `obvious` (the default) or `strict`, see [Modes](rules.md#modes). `--mode` on the command line overrides it.

`checker` is `ty` (the default) or `pyrefly`, see [Choosing the type checker](#choosing-the-type-checker).
`--checker` on the command line overrides it.

`require-final` is `true` (the default) or `false`. When it is `false`, an UPPER_CASE name does not need `Final`, see
[Constants without Final](rules.md#constants-without-final). It has no command line option.

`ignore` lists the rules that are off in every file, and `per-file-ignores` lists the rules that are off under a
path, see [Turning a rule off](rules.md#turning-a-rule-off). Both are empty by default and have no command line
option.

`[tool.gawain]` accepts only the keys above. Any other key, such as `exlcude`, is a usage error (exit 2), so
a misspelt setting cannot pass silently.

## Choosing the type checker

The types phase runs ty or pyrefly. ty is the default. Each checker comes with an extra of its own: `ty`
installs ty 1.0.0 or newer, and `pyrefly` installs pyrefly 1.4.1 or newer. gawain without an extra installs
neither.

A new version of a checker can report errors that the previous version did not. To choose when you upgrade, keep
the checker in the lock file of your project, or pin it next to gawain: `pip install "gawain[ty]" "ty==1.5.0"`.

To switch to pyrefly:

1. Install gawain with the `pyrefly` extra, which does not install ty:

   ```sh
   uv tool install "gawain[pyrefly]"
   # or
   pip install "gawain[pyrefly]"
   ```

2. Choose pyrefly in `pyproject.toml`:

   ```toml
   [tool.gawain]
   checker = "pyrefly"
   ```

   Or choose it for one run, which also overrides the config:

   ```sh
   gawain check src/ --checker pyrefly
   ```

To switch back, install the `ty` extra (`pip install "gawain[ty]"`), then remove the key or set
`checker = "ty"`. `--checker ty` overrides `checker = "pyrefly"` for one run.

gawain looks for the checker's executable (`ty` or `pyrefly`, with `.exe` on Windows) first in the directory of
the `gawain` executable, where pip and uv install it, and then on `PATH`. When it is found in neither place,
gawain exits with code 2 and names the package to install.

Each checker reads its own configuration: ty reads `[tool.ty]`, and pyrefly reads `pyrefly.toml` or
`[tool.pyrefly]`. The rules and severities are theirs. gawain prints each diagnostic as `ty[rule]` or
`pyrefly[rule]`. Errors fail the types phase, and warnings are printed and counted but do not fail it.

How gawain runs each one:

- ty: `ty check --output-format gitlab --exit-zero-on-warning -- FILES`.
- pyrefly: `pyrefly check --output-format json --summary=none --min-severity warn -- FILES`. Without a
  configuration, pyrefly uses its `basic` preset, which leaves out most checks, so it would not report
  `x: int = "a"`. So when none of the checked files finds a `pyrefly.toml`, or a `pyproject.toml` with a
  `[tool.pyrefly]` table, in its directory or a directory above it, gawain adds `--preset default`. When a
  configuration is found, gawain adds nothing, and the preset of that configuration applies.

## pre-commit

Add gawain to the development dependencies of your project (`uv add --dev "gawain[ty]"`), then run it from a
local hook:

```yaml
repos:
  - repo: local
    hooks:
      - id: gawain
        name: gawain
        entry: uv run gawain check src
        language: system
        types: [python]
        pass_filenames: false
```

The hook runs the gawain of your project, at the version in your lock file. PyPI has prebuilt wheels for Linux,
macOS and Windows x64, so nothing is compiled there. The type checker runs in the project's environment, so it
finds the packages your code imports.

`pass_filenames: false` makes every run check the whole of `src`, as `gawain check src` does in a terminal, so
`exclude` in `[tool.gawain]` applies. The hook runs when a commit has a Python file.

### Without a dependency in the project

This repository is also a pre-commit hook, which installs gawain and ty 1.5.0 in an environment of its own:

```yaml
repos:
  - repo: https://github.com/matheuzgomes/gawain
    rev: v0.4.0
    hooks:
      - id: gawain
```

It has two limits:

- The type checker finds the packages your code imports only when they are installed in a `.venv` directory at
  the root of the repository, where `uv sync` puts them. Without that directory, it reports every import of an
  installed package as unresolved, so run the annotation checks only, with `args: [--no-types]`.
- pre-commit builds gawain from source the first time, which needs network access. The build uses the `cargo` on
  `PATH`, which must be Rust 1.97 or newer. When there is none, it downloads a Rust toolchain.

To use pyrefly in this hook, replace the ty dependency and choose pyrefly in `[tool.gawain]`:

```yaml
repos:
  - repo: https://github.com/matheuzgomes/gawain
    rev: v0.4.0
    hooks:
      - id: gawain
        additional_dependencies: ["pyrefly==1.5.3"]
```

pre-commit passes the staged file names to gawain, so `exclude` in `[tool.gawain]` does not apply there. To
leave files out of the hook, use pre-commit's own `exclude:` option:

```yaml
repos:
  - repo: https://github.com/matheuzgomes/gawain
    rev: v0.4.0
    hooks:
      - id: gawain
        exclude: ^tests/fixtures/
```

This hook runs serially, and pre-commit may split a long list of files into several runs. Class resolution
across files sees only the files of one run. A class whose base is defined in a file of another run is
treated as having an external base: attributes set through `self` are then not checked, and an Enum
subclass of such a base may have its plain members reported. To see every cross-file case, use the local hook
above, or run `gawain check` on the whole tree in one run, for example in CI.
