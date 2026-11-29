//! `cargo xtask release <patch|minor|major|X.Y.Z> [--dry-run] [--yes] [--no-push]`
//!
//! Cuts a version of ScriptFX from a clean `main` that has everything `origin/main` has:
//!
//! 1. sets the one workspace version (`Cargo.toml`, `[workspace.package]`; `Cargo.lock` follows);
//! 2. puts the version's notes at the top of `CHANGELOG.md`, written by git-cliff from the commit
//!    messages since the last version (`cliff.toml`: `feat:`, `fix:`, `docs:` … become sections);
//! 3. commits `chore(release): vX.Y.Z`, tags `vX.Y.Z` and pushes both at once.
//!
//! The tag's CI run (`.github/workflows/build.yml`) builds the release; its notes are that
//! `CHANGELOG.md` section, and CI refuses a tag that doesn't match the version.
//!
//! `--dry-run` shows the version and its notes and changes nothing. Without `--yes` it asks before
//! writing anything. `--no-push` stops after tagging (then `git push --atomic origin main vX.Y.Z`).
//! Needs git-cliff: `cargo install git-cliff`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const USAGE: &str = "\
usage: cargo xtask release <patch|minor|major|X.Y.Z> [--dry-run] [--yes] [--no-push]

  patch, minor, major   bump that part of the version (0.1.0 → 0.1.1, 0.2.0, 1.0.0)
  X.Y.Z                 this exact version (not lower than the current one)
  --dry-run             show the version and its changelog section, change nothing
  --yes                 don't ask before writing, committing and pushing
  --no-push             commit and tag, but don't push";

pub fn run(args: &[String]) -> Result<(), String> {
    let mut wanted = None;
    let (mut dry_run, mut yes, mut push) = (false, false, true);
    for arg in args {
        match arg.as_str() {
            "--dry-run" => dry_run = true,
            "--yes" | "-y" => yes = true,
            "--no-push" => push = false,
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            a if a.starts_with('-') => return Err(format!("unknown option {a}\n\n{USAGE}")),
            a if wanted.is_none() => wanted = Some(a),
            a => return Err(format!("one version at a time, got {a} as well\n\n{USAGE}")),
        }
    }
    let wanted = wanted.ok_or_else(|| USAGE.to_owned())?;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().map_err(|e| format!("{}: {e}", root.display()))?;

    // Is this a good moment for a release?
    let branch = capture(&root, "git", &["rev-parse", "--abbrev-ref", "HEAD"])?;
    if branch != "main" {
        return Err(format!("releases are cut from main, and this is {branch}"));
    }
    if !capture(&root, "git", &["status", "--porcelain"])?.is_empty() {
        return Err("there are uncommitted changes: commit or stash them first".into());
    }
    capture(&root, "git", &["fetch", "--quiet", "origin", "main"])?;
    if !succeeds(&root, "git", &["merge-base", "--is-ancestor", "origin/main", "HEAD"]) {
        return Err("origin/main has commits this main hasn't: git pull first".into());
    }
    if !succeeds(&root, "git-cliff", &["--version"]) {
        return Err("git-cliff isn't installed: cargo install git-cliff".into());
    }

    let manifest_path = root.join("Cargo.toml");
    let manifest = std::fs::read_to_string(&manifest_path).map_err(|e| format!("Cargo.toml: {e}"))?;
    let current = workspace_version(&manifest).ok_or("Cargo.toml has no version in [workspace.package]")?;
    let next = next_version(&current, wanted)?;
    let tag = format!("v{next}");
    let tag_ref = format!("refs/tags/{tag}");
    if succeeds(&root, "git", &["rev-parse", "--quiet", "--verify", &tag_ref])
        || succeeds(&root, "git", &["ls-remote", "--exit-code", "--tags", "origin", &tag_ref])
    {
        return Err(format!("{tag} exists already"));
    }

    let notes = capture(&root, "git-cliff", &["--unreleased", "--tag", &tag, "--strip", "header"])?;
    println!("ScriptFX {current} → {next}\n\n{notes}\n");
    if dry_run {
        println!("Dry run: nothing changed.");
        return Ok(());
    }
    let then = if push { ", tag and push" } else { " and tag" };
    if !yes && !ask(&format!("Write this to CHANGELOG.md, commit{then} {tag}? [y/N] "))? {
        return Err("stopped, nothing changed".into());
    }

    if next != current {
        let updated = with_workspace_version(&manifest, &next).ok_or("couldn't set the version in Cargo.toml")?;
        std::fs::write(&manifest_path, updated).map_err(|e| format!("Cargo.toml: {e}"))?;
        // Rewrites our own crates' entries in Cargo.lock; no dependency changes.
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
        exec(&root,&cargo, &["update", "--workspace", "--offline", "--quiet"])
            .or_else(|_| exec(&root,&cargo, &["update", "--workspace", "--quiet"]))?;
    }
    if root.join("CHANGELOG.md").exists() {
        exec(&root,"git-cliff", &["--unreleased", "--tag", &tag, "--prepend", "CHANGELOG.md"])?;
    } else {
        exec(&root,"git-cliff", &["--tag", &tag, "--output", "CHANGELOG.md"])?;
    }
    exec(&root,"git", &["add", "Cargo.toml", "Cargo.lock", "CHANGELOG.md"])?;
    exec(&root,"git", &["commit", "--quiet", "-m", &format!("chore(release): {tag}")])?;
    exec(&root,"git", &["tag", "-a", &tag, "-m", &format!("ScriptFX {tag}")])?;
    if push {
        exec(&root,"git", &["push", "--atomic", "origin", "main", &tag])?;
        println!("\nPushed {tag}. CI builds the release now (about 15 minutes); it appears under Releases on GitHub.");
    } else {
        println!("\nCommitted and tagged {tag}, not pushed. To publish it: git push --atomic origin main {tag}");
    }
    Ok(())
}

/// The `version` in `[workspace.package]`.
fn workspace_version(manifest: &str) -> Option<String> {
    let mut section = "";
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            section = line;
        } else if section == "[workspace.package]" {
            if let Some(v) = version_value(line) {
                return Some(v.to_owned());
            }
        }
    }
    None
}

/// `manifest` with the `version` in `[workspace.package]` set to `version`, everything else as is.
fn with_workspace_version(manifest: &str, version: &str) -> Option<String> {
    let mut section = "";
    let mut done = false;
    let mut out = String::with_capacity(manifest.len());
    for line in manifest.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            section = trimmed;
        } else if !done && section == "[workspace.package]" {
            if let Some(old) = version_value(trimmed) {
                out.push_str(&line.replacen(&format!("\"{old}\""), &format!("\"{version}\""), 1));
                done = true;
                continue;
            }
        }
        out.push_str(line);
    }
    done.then_some(out)
}

/// `x` from `version = "x"`.
fn version_value(line: &str) -> Option<&str> {
    let value = line.strip_prefix("version")?.trim_start().strip_prefix('=')?.trim();
    value.strip_prefix('"')?.split('"').next()
}

/// The version after `current`: `patch`, `minor`, `major`, or an exact one (`0.3.0`, `v0.3.0`).
fn next_version(current: &str, wanted: &str) -> Result<String, String> {
    let (major, minor, patch, pre) =
        parse_version(current).ok_or_else(|| format!("can't read the current version {current}"))?;
    let bump = |next: String| match pre {
        Some(_) => Err(format!("{current} is a pre-release: give the next version exactly")),
        None => Ok(next),
    };
    match wanted {
        "patch" => bump(format!("{major}.{minor}.{}", patch + 1)),
        "minor" => bump(format!("{major}.{}.0", minor + 1)),
        "major" => bump(format!("{}.0.0", major + 1)),
        exact => {
            let exact = exact.strip_prefix('v').unwrap_or(exact);
            let (a, b, c, _) = parse_version(exact)
                .ok_or_else(|| format!("{exact}: not patch, minor, major or a version like 0.2.0"))?;
            if (a, b, c) < (major, minor, patch) {
                return Err(format!("{exact} is lower than the current version {current}"));
            }
            Ok(exact.to_owned())
        }
    }
}

/// `1.2.3` or `1.2.3-beta.1` → (1, 2, 3, the pre-release part).
fn parse_version(v: &str) -> Option<(u64, u64, u64, Option<&str>)> {
    let (core, pre) = match v.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (v, None),
    };
    if pre.is_some_and(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')) {
        return None;
    }
    let mut parts = core.split('.').map(|n| n.parse::<u64>().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??, pre);
    parts.next().is_none().then_some(version)
}

/// Runs a command and returns what it printed (trimmed), or its error output.
fn capture(root: &Path, program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program).args(args).current_dir(root).output().map_err(|e| format!("{program}: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{program} {} failed: {}", args.join(" "), err.trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Runs a command with its output shown.
fn exec(root: &Path, program: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new(program).args(args).current_dir(root).status().map_err(|e| format!("{program}: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("{program} {} failed", args.join(" "))) }
}

fn succeeds(root: &Path, program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .current_dir(root)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn ask(question: &str) -> Result<bool, String> {
    print!("{question}");
    std::io::stdout().flush().map_err(|e| e.to_string())?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).map_err(|e| e.to_string())?;
    Ok(matches!(answer.trim(), "y" | "Y" | "yes"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = "[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.package]\n\
        # The one version of ScriptFX\nversion = \"0.1.0\"\nedition = \"2024\"\nrust-version = \"1.89\"\n\n\
        [patch.crates-io]\nnice-plug = { path = \"vendor/nice-plug\" }\n";

    #[test]
    fn reads_and_sets_the_workspace_version() {
        assert_eq!(workspace_version(MANIFEST).as_deref(), Some("0.1.0"));
        let bumped = with_workspace_version(MANIFEST, "0.2.0").unwrap();
        assert_eq!(bumped, MANIFEST.replace("version = \"0.1.0\"", "version = \"0.2.0\""));
        assert_eq!(workspace_version(&bumped).as_deref(), Some("0.2.0"));
        // A crate's own [package] version isn't the workspace's.
        assert_eq!(with_workspace_version("[package]\nversion = \"1.0.0\"\n", "2.0.0"), None);
    }

    #[test]
    fn the_workspace_has_a_version() {
        let manifest = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.toml")).unwrap();
        let version = workspace_version(&manifest).expect("a version in [workspace.package]");
        assert!(parse_version(&version).is_some(), "{version}");
    }

    #[test]
    fn bumps_versions() {
        assert_eq!(next_version("0.1.0", "patch").unwrap(), "0.1.1");
        assert_eq!(next_version("0.1.3", "minor").unwrap(), "0.2.0");
        assert_eq!(next_version("0.9.2", "major").unwrap(), "1.0.0");
        assert_eq!(next_version("0.1.0", "0.1.0").unwrap(), "0.1.0");
        assert_eq!(next_version("0.1.0", "v0.3.0").unwrap(), "0.3.0");
        assert_eq!(next_version("0.2.0", "1.0.0-beta.1").unwrap(), "1.0.0-beta.1");
        assert_eq!(next_version("1.0.0-beta.1", "1.0.0").unwrap(), "1.0.0");
        assert!(next_version("1.0.0-beta.1", "patch").is_err());
        assert!(next_version("0.2.0", "0.1.9").is_err());
        assert!(next_version("0.2.0", "two").is_err());
        assert!(next_version("0.2.0", "0.2").is_err());
    }
}
