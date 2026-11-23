//! `cargo xtask <command>`: the project's own tasks, so every contributor and CI run the same
//! commands with the same profile and feature set (another feature set or profile rebuilds CubeCL
//! and wgpu from scratch).
//!
//! | Command | Does |
//! |---|---|
//! | `build` | `cargo build --workspace --profile validate`, minus kitchen.toml [build] exclude |
//! | `test [-- <filters>]` | the same build's tests; narrow by name, never by `-p` (other features, a rebuild) |
//! | `check-layers` | every crate in its layer, no forbidden or isolated dependency (kitchen.toml) |
//! | `new-op <name>` | a new operation in `<px>-ops`: launcher, kernel, runtime test |
//! | `release-check <tag>` | the tag (`v1.2.3`) matches the workspace version |
//!
//! Generic on purpose: everything project-specific is read from kitchen.toml.

mod config;
mod layers;
mod new_op;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = workspace_root();
    let result = match args.first().map(String::as_str) {
        Some("build") => build(&root, &args[1..]),
        Some("test") => test(&root, &args[1..]),
        Some("check-layers") => layers::check(&root),
        Some("new-op") => match args.get(1) {
            Some(name) => new_op::create(&root, name),
            None => Err("usage: cargo xtask new-op <name>".into()),
        },
        Some("release-check") => match args.get(1) {
            Some(tag) => release_check(&root, tag),
            None => Err("usage: cargo xtask release-check <tag>".into()),
        },
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("xtask: {message}");
            ExitCode::FAILURE
        }
    }
}

const USAGE: &str =
    "usage: cargo xtask <build | test [-- <filters>] | check-layers | new-op <name> | release-check <tag>>";

/// A task's failure, said in one message.
pub type TaskResult = Result<(), String>;

/// The workspace root: xtask's own manifest is one folder below it.
fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask sits in the workspace root").to_path_buf()
}

/// `cargo <args>` in the workspace root, failing when cargo does.
pub fn cargo(root: &Path, args: &[String]) -> TaskResult {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    eprintln!("xtask: cargo {}", args.join(" "));
    let status = Command::new(cargo).args(args).current_dir(root).status().map_err(|e| format!("cargo: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("cargo {} failed ({status})", args.join(" "))) }
}

/// `--workspace --exclude … --profile …`: the one build every command shares.
fn workspace_args(root: &Path) -> Result<Vec<String>, String> {
    let config = config::Kitchen::load(root)?;
    let mut args = vec!["--workspace".to_string()];
    for crate_name in &config.build.exclude {
        args.extend(["--exclude".to_string(), crate_name.clone()]);
    }
    args.extend(["--profile".to_string(), config.build.profile.clone()]);
    Ok(args)
}

fn build(root: &Path, extra: &[String]) -> TaskResult {
    let mut args = vec!["build".to_string()];
    args.extend(workspace_args(root)?);
    args.extend(extra.iter().cloned());
    cargo(root, &args)
}

/// Tests of the one build. Arguments after `--` go to the test binaries (name filters).
fn test(root: &Path, extra: &[String]) -> TaskResult {
    let mut args = vec!["test".to_string()];
    args.extend(workspace_args(root)?);
    args.extend(extra.iter().cloned());
    cargo(root, &args)
}

/// The tag a release is cut from must name the workspace version (`v` + `[workspace.package]`).
fn release_check(root: &Path, tag: &str) -> TaskResult {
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
