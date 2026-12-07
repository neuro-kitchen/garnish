//! `cargo xtask <command>`: garnish's own tasks.
//!
//! | Command | Does |
//! |---|---|
//! | `build [args]` | the one build: the workspace with the profile and features of `garnish.toml`'s `[build]` |
//! | `test [args] [-- filters]` | the tests of that build (narrow by test name after `--`, never with `-p`) |
//! | `check-layers` | every crate in its place, dependencies by the layout's rules (`garnish.toml`); no Rust file over 1000 lines (a warning past 500) |
//! | `new-op <name>` | a new operation in `garnish-ops`, laid out as every operation is |
//! | `release-check <tag>` | the tag names the workspace version (`v` + `[workspace.package]`) |
//!
//! The layout check (dsp-kitchen's, from its plan 52): where a crate sits follows from its
//! folder (`packages/<package>/<part>/`, `apps/<app>/`, `apps/<app>/plugins/`, `tools/`), and the
//! folder says what it may depend on: packages on packages (earlier packages, earlier parts),
//! apps on packages and their own crates, a plugin on its own app's `api/` only, tools on packages
//! only. Every crate declares the project's licence or the one `garnish.toml` names for it; a
//! dependency against the rules that exists is listed as an exception, with why, and an exception
//! that no longer happens fails the check too. Two finer rules garnish keeps from its layers:
//! `[crates.<name>]` forbids outside or workspace crates to one crate (the view models never draw,
//! the views never reach the runtime), and `[[rules.only]]` keeps a crate to the ones named (Polars
//! only in garnish-core).

mod new_op;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use serde::Deserialize;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask sits in the workspace root").to_path_buf();
    let result = match args.first().map(String::as_str) {
        Some("build") => cargo(&root, "build", &args[1..]),
        Some("test") => cargo(&root, "test", &args[1..]),
        Some("clippy") => cargo(&root, "clippy", &args[1..]),
        Some("check-layers") => check(&root),
        Some("check-lines") => check_lines(&root),
        Some("new-op") => match args.get(1) {
            Some(name) => config(&root).and_then(|c| new_op::create(&root, name, &c.project.prefix, c.project.gpu)),
            None => Err("usage: cargo xtask new-op <name>".into()),
        },
        Some("release-check") => match args.get(1) {
            Some(tag) => release_check(&root, tag),
            None => Err("usage: cargo xtask release-check <tag>".into()),
        },
        _ => Err(
            "usage: cargo xtask <build | test [-- <filters>] | clippy | check-layers | check-lines | new-op <name> | release-check <tag>>"
                .into(),
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("xtask: {message}");
            ExitCode::FAILURE
        }
    }
}

#[derive(Debug, Deserialize)]
struct Config {
    project: Project,
    #[serde(default)]
    build: Build,
    layout: Layout,
    #[serde(default)]
    places: BTreeMap<String, Place>,
    /// One crate's own rules, on top of its place's (its `forbid` applies to workspace crates too).
    #[serde(default)]
    crates: BTreeMap<String, Place>,
    #[serde(default)]
    rules: Rules,
}

#[derive(Debug, Deserialize)]
struct Project {
    /// The crates' prefix (`garnish`): `new-op` adds to `<prefix>-ops`.
    prefix: String,
    /// Whether operations are GPU kernels (`new-op` writes a launcher and a kernel).
    #[serde(default)]
    gpu: bool,
    license: String,
    /// Crates under another licence (a model's upstream's), with it.
    #[serde(default)]
    licenses: BTreeMap<String, String>,
}

/// The one build: what `cargo xtask build` and `test` pass, so neither rebuilds what the other
/// built.
#[derive(Debug, Default, Deserialize)]
struct Build {
    /// The profile (`validate`).
    #[serde(default)]
    profile: Option<String>,
    /// Crates left out of both (the Python extension: built by maturin).
    #[serde(default)]
    exclude: Vec<String>,
    /// Crates left out of the tests only (a binary with no tests of its own).
    #[serde(default)]
    exclude_tests: Vec<String>,
    /// Features of both (`crate/feature`).
    #[serde(default)]
    features: Vec<String>,
}

fn config(root: &Path) -> Result<Config, String> {
    let path: PathBuf = root.join("garnish.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// `cargo <verb> --workspace` with the build's profile, exclusions and features, then `extra`.
/// When `extra` names packages (`-p` / `--package`), `--workspace`, exclusions, and workspace
/// features are omitted so single-crate checks work cleanly.
fn cargo(root: &Path, verb: &str, extra: &[String]) -> Result<(), String> {
    let build = config(root)?.build;
    let has_package = extra.iter().any(|a| a == "-p" || a == "--package" || a.starts_with("--package="));
    let mut args = vec![verb.to_string()];
    if !has_package {
        args.push("--workspace".to_string());
        let excluded = build.exclude.iter().chain(if verb == "test" { build.exclude_tests.iter() } else { [].iter() });
        for e in excluded {
            args.extend(["--exclude".to_string(), e.clone()]);
        }
    }
    if let Some(p) = &build.profile {
        args.extend(["--profile".to_string(), p.clone()]);
    }
    if !has_package && !build.features.is_empty() {
        args.extend(["--features".to_string(), build.features.join(",")]);
    }
    args.extend(extra.iter().cloned());
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    eprintln!("xtask: cargo {}", args.join(" "));
    let status = Command::new(cargo).args(&args).current_dir(root).status().map_err(|e| format!("cargo: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("cargo {verb} failed")) }
}

#[derive(Debug, Default, Deserialize)]
struct Layout {
    /// The packages, lowest first: a package sees itself and the ones before it.
    packages: Vec<String>,
    /// The parts of a package, lowest first: a part sees itself and the ones before it.
    parts: Vec<String>,
}

/// Outside crates a place may not depend on (by name prefix), unless allowed.
#[derive(Debug, Default, Deserialize)]
struct Place {
    #[serde(default)]
    forbid: Vec<String>,
    #[serde(default)]
    allow: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
struct Rules {
    /// Dependencies against the rules, known and scheduled to go: each names why.
    #[serde(default)]
    exceptions: Vec<Exception>,
    /// Crates only the named ones may depend on.
    #[serde(default)]
    only: Vec<Only>,
    /// Maximum lines per Rust source file (defaults to 1000).
    #[serde(default)]
    max_file_lines: Option<usize>,
    /// Files allowed to exceed `max_file_lines` (tracked for split).
    #[serde(default)]
    line_exceptions: Vec<String>,
}

/// `crate` reached only from `allowed_in`; everyone else uses `instead`.
#[derive(Debug, Deserialize)]
struct Only {
    #[serde(rename = "crate")]
    name: String,
    allowed_in: Vec<String>,
    instead: String,
}

#[derive(Debug, Deserialize)]
struct Exception {
    #[serde(rename = "crate")]
    name: String,
    depends_on: String,
    why: String,
}

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    license: Option<String>,
    manifest_path: PathBuf,
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Dependency {
    name: String,
    kind: Option<String>,
}

/// Where a crate sits, read from its folder.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Home {
    /// `packages/<package>/<part>/…`, as indices into `[layout]`.
    Package { package: usize, part: usize },
    /// `apps/<app>/…`; `plugin` under `apps/<app>/plugins/`, `api` under `apps/<app>/api/`.
    App { app: String, plugin: bool, api: bool },
    /// `tools/…`
    Tool,
    /// `benches/…`, `xtask/`: never published, no rule.
    Free,
}

impl Home {
    fn place<'a>(&self, layout: &'a Layout) -> &'a str {
        match self {
            Home::Package { part, .. } => &layout.parts[*part],
            Home::App { .. } => "apps",
            Home::Tool => "tools",
            Home::Free => "free",
        }
    }
}

fn home_of(layout: &Layout, root: &Path, package: &Package) -> Result<Home, String> {
    let dir = package.manifest_path.parent().unwrap_or(root);
    let rel = dir.strip_prefix(root).map_err(|_| format!("`{}` is outside the workspace", package.name))?;
    let parts: Vec<&str> = rel.iter().filter_map(|p| p.to_str()).collect();
    let bad =
        || format!("`{}` sits in `{}`, which is no place of garnish.toml's [layout]", package.name, rel.display());
    match parts.as_slice() {
        ["packages", pkg, part, ..] => {
            let package = layout.packages.iter().position(|p| p == pkg).ok_or_else(bad)?;
            let part = layout.parts.iter().position(|p| p == part).ok_or_else(bad)?;
            Ok(Home::Package { package, part })
        }
        ["apps", app, rest @ ..] => Ok(Home::App {
            app: app.to_string(),
            plugin: rest.first() == Some(&"plugins"),
            api: rest.first() == Some(&"api"),
        }),
        ["tools", ..] => Ok(Home::Tool),
        ["benches", ..] | ["xtask"] => Ok(Home::Free),
        _ => Err(bad()),
    }
}

/// Whether a crate at `from` may depend on one at `to` (rules 1–4 of garnish.toml).
fn may_depend(from: &Home, to: &Home) -> bool {
    match (from, to) {
        (Home::Free, _) => true,
        (_, Home::Free) => false,
        (Home::Package { package: a, part: p }, Home::Package { package: b, part: q }) => b < a || (a == b && q <= p),
        (Home::Package { .. }, _) => false,
        (Home::App { app: a, plugin, .. }, Home::App { app: b, api, .. }) => a == b && (!plugin || *api),
        (Home::App { .. }, Home::Package { .. }) => true,
        (Home::App { .. }, Home::Tool) => false,
        (Home::Tool, Home::Package { .. }) => true,
        (Home::Tool, _) => false,
    }
}

fn check(root: &Path) -> Result<(), String> {
    let config = config(root)?;
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let output = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(format!("cargo metadata failed: {}", String::from_utf8_lossy(&output.stderr)));
    }
    let metadata: Metadata = serde_json::from_slice(&output.stdout).map_err(|e| format!("cargo metadata: {e}"))?;
    let root = root.canonicalize().map_err(|e| format!("{}: {e}", root.display()))?;

    let mut problems = Vec::new();
    let mut homes: BTreeMap<&str, Home> = BTreeMap::new();
    for package in &metadata.packages {
        match home_of(&config.layout, &root, package) {
            Ok(home) => {
                homes.insert(package.name.as_str(), home);
            }
            Err(e) => problems.push(e),
        }
    }

    let mut used = BTreeSet::new();
    for package in &metadata.packages {
        let Some(home) = homes.get(package.name.as_str()) else { continue };
        let expected = config.project.licenses.get(&package.name).unwrap_or(&config.project.license);
        let declared = package.license.as_deref().unwrap_or("(none)");
        if declared != expected {
            problems
                .push(format!("`{}` declares licence `{declared}`, garnish.toml expects `{expected}`", package.name));
        }
        let place = home.place(&config.layout);
        let own = config.crates.get(&package.name);
        for dependency in &package.dependencies {
            if dependency.kind.as_deref() == Some("dev") {
                continue;
            }
            if let Some(rules) = own
                && rules.forbid.iter().any(|p| dependency.name.starts_with(p.as_str()))
                && !rules.allow.contains(&dependency.name)
            {
                problems.push(format!(
                    "`{}` depends on `{}`, which garnish.toml forbids it",
                    package.name, dependency.name
                ));
            }
            if let Some(only) = config.rules.only.iter().find(|o| o.name == dependency.name)
                && !only.allowed_in.contains(&package.name)
            {
                problems.push(format!(
                    "`{}` depends on `{}`: only {} may (use `{}`)",
                    package.name,
                    dependency.name,
                    only.allowed_in.join(", "),
                    only.instead
                ));
            }
            let Some(theirs) = homes.get(dependency.name.as_str()) else {
                if let Some(rules) = config.places.get(place) {
                    let forbidden = rules.forbid.iter().any(|p| dependency.name.starts_with(p.as_str()))
                        && !rules.allow.contains(&dependency.name);
                    if forbidden {
                        problems.push(format!(
                            "`{}` ({place}) depends on `{}`, which {place} may not reach",
                            package.name, dependency.name
                        ));
                    }
                }
                continue;
            };
            if may_depend(home, theirs) {
                continue;
            }
            if config.rules.exceptions.iter().any(|e| e.name == package.name && e.depends_on == dependency.name) {
                used.insert((package.name.clone(), dependency.name.clone()));
                continue;
            }
            problems.push(format!(
                "`{}` ({place}) depends on `{}` ({}), against the layout's rules",
                package.name,
                dependency.name,
                theirs.place(&config.layout)
            ));
        }
    }
    for e in &config.rules.exceptions {
        if !used.contains(&(e.name.clone(), e.depends_on.clone())) {
            problems.push(format!(
                "garnish.toml: the exception `{}` → `{}` no longer happens: remove it",
                e.name, e.depends_on
            ));
        }
    }
    problems.extend(file_lengths(&root));
    if problems.is_empty() {
        eprintln!("xtask: {} crates, every one in its place", homes.len());
        for e in &config.rules.exceptions {
            eprintln!("  known exception: `{}` → `{}` ({})", e.name, e.depends_on, e.why);
        }
        Ok(())
    } else {
        for p in &problems {
            eprintln!("  {p}");
        }
        Err(format!("{} layout rule(s) broken (garnish.toml)", problems.len()))
    }
}

/// Past this many lines a Rust file is split (a concept of several files is a folder).
const MAX_LINES: usize = 1000;
/// Past this many lines a Rust file is worth a look.
const WARN_LINES: usize = 500;

/// Standalone line-length check (zero compilation, matches kitchen/lucem/dsp-kitchen).
fn check_lines(root: &Path) -> Result<(), String> {
    let cfg = config(root)?;
    let max = cfg.rules.max_file_lines.unwrap_or(MAX_LINES);
    let root = root.canonicalize().map_err(|e| format!("{}: {e}", root.display()))?;
    let mut files = Vec::new();
    for top in ["packages", "apps", "xtask"] {
        walk_rs(&root.join(top), &mut files);
    }
    files.sort();
    let mut problems = Vec::new();
    let mut used = BTreeSet::new();
    for f in &files {
        let lines = std::fs::read_to_string(f).map(|t| t.lines().count()).unwrap_or(0);
        let shown = f.strip_prefix(&root).unwrap_or(f).display().to_string();
        if lines >= max {
            if cfg.rules.line_exceptions.contains(&shown) {
                used.insert(shown);
            } else {
                problems.push(format!("{shown}: {lines} lines (max {max}: split it into a folder)"));
            }
        }
    }
    for ex in &cfg.rules.line_exceptions {
        if !used.contains(ex) {
            problems.push(format!("garnish.toml: line_exception `{ex}` is now under {max} lines: remove it"));
        }
    }
    if problems.is_empty() {
        eprintln!(
            "xtask: {} Rust files checked (max {} lines, {} known exception(s))",
            files.len(),
            max,
            cfg.rules.line_exceptions.len()
        );
        Ok(())
    } else {
        for p in &problems {
            eprintln!("  {p}");
        }
        Err(format!("{} file(s) over {max} lines", problems.len()))
    }
}

fn walk_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let path = e.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "target" && !n.to_string_lossy().starts_with('.')) {
                walk_rs(&path, out);
            }
        } else if path.extension().is_some_and(|x| x == "rs") {
            out.push(path);
        }
    }
}

/// A problem for every Rust file under `packages/`, `apps/` and `xtask/` over [`MAX_LINES`]; a
/// warning printed for those over [`WARN_LINES`].
fn file_lengths(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    for top in ["packages", "apps", "xtask"] {
        walk_rs(&root.join(top), &mut files);
    }
    files.sort();
    let mut problems = Vec::new();
    for f in files {
        let lines = std::fs::read_to_string(&f).map(|t| t.lines().count()).unwrap_or(0);
        let shown = f.strip_prefix(root).unwrap_or(&f).display().to_string();
        if lines > MAX_LINES {
            problems.push(format!("{shown}: {lines} lines (at most {MAX_LINES}: split it into a folder)"));
        } else if lines > WARN_LINES {
            eprintln!("  warning: {shown}: {lines} lines (over {WARN_LINES})");
        }
    }
    problems
}

/// The tag a release is cut from must name the workspace version (`v` + `[workspace.package]`).
fn release_check(root: &Path, tag: &str) -> Result<(), String> {
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).map_err(|e| format!("Cargo.toml: {e}"))?;
    let manifest: toml::Table = manifest.parse().map_err(|e| format!("Cargo.toml: {e}"))?;
    let version = manifest
        .get("workspace")
        .and_then(|w| w.get("package"))
        .and_then(|p| p.get("version"))
        .and_then(|v| v.as_str())
        .ok_or("Cargo.toml has no [workspace.package] version")?;
    if tag.strip_prefix('v') == Some(version) {
        Ok(())
    } else {
        Err(format!("tag {tag} does not match the workspace version {version}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pkg(package: usize, part: usize) -> Home {
        Home::Package { package, part }
    }
    fn app(name: &str) -> Home {
        Home::App { app: name.into(), plugin: false, api: false }
    }

    #[test]
    fn layout_rules() {
        // packages = [garnish, python]; parts = [lib, domain, bindings]
        assert!(may_depend(&pkg(0, 1), &pkg(0, 0)), "domain sees lib");
        assert!(!may_depend(&pkg(0, 0), &pkg(0, 1)), "lib never sees domain");
        assert!(may_depend(&pkg(1, 2), &pkg(0, 1)), "the bindings see garnish's domain");
        assert!(!may_depend(&pkg(0, 1), &pkg(1, 2)), "garnish never sees the bindings");
        assert!(!may_depend(&pkg(0, 0), &app("desktop")), "a package never knows an app");
        assert!(may_depend(&app("desktop"), &pkg(0, 1)));
        assert!(!may_depend(&app("desktop"), &app("cli")), "an app never sees another");
    }
}
