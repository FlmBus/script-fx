//! `cargo xtask release <patch|minor|major|auto|X.Y.Z> [--dry-run] [--check] [--yes] [--no-push]
//! [--summary <text> | --summary-file <path>]`
//!
//! Cuts a version of ScriptFX from a clean `main` (or a checkout of exactly `origin/main`, such as
//! the nightly release bot's worktree) that has everything `origin/main` has:
//!
//! 1. sets the one workspace version (`Cargo.toml`, `[workspace.package]`; `Cargo.lock` follows);
//! 2. puts the version's notes at the top of `CHANGELOG.md`, written by git-cliff from the commit
//!    messages since the last version (`cliff.toml`: `feat:`, `fix:`, `docs:` … become sections),
//!    with the `--summary` paragraph, if given, right under the version's heading;
//! 3. commits `chore(release): vX.Y.Z`, tags `vX.Y.Z` and pushes both at once.
//!
//! The tag's CI run (`.github/workflows/build.yml`) builds the release; its notes are that
//! `CHANGELOG.md` section, and CI refuses a tag that doesn't match the version.
//!
//! `auto` picks the bump from the commits since the last version (see [`auto_level`]): nothing
//! to release when none of them is a `feat`, `fix`, `perf`, `refactor` or breaking change, and
//! no release unless CI passed on the commit being released. `--check` only answers "is a release
//! due?" (exit code 0 yes, 2 no) and changes nothing; the nightly bot's precheck uses it.
//!
//! `--dry-run` shows the version and its notes and changes nothing. Without `--yes` it asks before
//! writing anything. `--no-push` stops after tagging (then `git push --atomic origin HEAD:main vX.Y.Z`).
//! Needs git-cliff (`cargo install git-cliff`), and for `auto` the GitHub CLI (`gh`), logged in.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const USAGE: &str = "\
usage: cargo xtask release <patch|minor|major|auto|X.Y.Z> [options]

  patch, minor, major   bump that part of the version (0.1.0 → 0.1.1, 0.2.0, 1.0.0)
  auto                  bump by the commits since the last version, only once CI passed on them:
                        breaking → major (minor while 0.x), feat → minor, fix/perf/refactor → patch,
                        anything else alone → nothing to release
  X.Y.Z                 this exact version (not lower than the current one)
  --dry-run             show the version and its changelog section, change nothing
  --check               with auto: exit 0 if a release is due, 2 if not; change nothing
  --summary <text>      a short description, put under the version's heading in CHANGELOG.md
  --summary-file <path> the same, read from a file
  --yes                 don't ask before writing, committing and pushing
  --no-push             commit and tag, but don't push";

/// The exit code of `--check` when no release is due.
const NOT_DUE: i32 = 2;

pub fn run(args: &[String]) -> Result<(), String> {
    let mut wanted = None;
    let (mut dry_run, mut check, mut yes, mut push) = (false, false, false, true);
    let mut summary = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--dry-run" => dry_run = true,
            "--check" => check = true,
            "--yes" | "-y" => yes = true,
            "--no-push" => push = false,
            "--summary" => {
                let text = args.next().ok_or("--summary needs a text")?;
                summary = Some(text.clone());
            }
            "--summary-file" => {
                let path = args.next().ok_or("--summary-file needs a path")?;
                summary = Some(std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?);
            }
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
    if check && wanted != "auto" {
        return Err("--check goes with auto".into());
    }
    let summary = summary.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
    if let Some(s) = &summary {
        // CI cuts the release notes at the next `## ` line; headings would also break the layout.
        if s.lines().any(|l| l.trim_start().starts_with('#')) {
            return Err("the summary is a plain paragraph: no lines starting with #".into());
        }
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().map_err(|e| format!("{}: {e}", root.display()))?;

    // Is this a good moment for a release?
    if !capture(&root, "git", &["status", "--porcelain"])?.is_empty() {
        return Err("there are uncommitted changes: commit or stash them first".into());
    }
    capture(&root, "git", &["fetch", "--quiet", "origin", "main"])?;
    let branch = capture(&root, "git", &["rev-parse", "--abbrev-ref", "HEAD"])?;
    let head = capture(&root, "git", &["rev-parse", "HEAD"])?;
    let origin_main = capture(&root, "git", &["rev-parse", "origin/main"])?;
    // A worktree can't have main checked out a second time, so the bot's is detached at origin/main.
    if branch != "main" && head != origin_main {
        return Err(format!("releases are cut from main (or a checkout of origin/main), and this is {branch}"));
    }
    if !succeeds(&root, "git", &["merge-base", "--is-ancestor", "origin/main", "HEAD"]) {
        return Err("origin/main has commits this main hasn't: git pull first".into());
    }
    if !check && !succeeds(&root, "git-cliff", &["--version"]) {
        return Err("git-cliff isn't installed: cargo install git-cliff".into());
    }

    let manifest_path = root.join("Cargo.toml");
    let manifest = std::fs::read_to_string(&manifest_path).map_err(|e| format!("Cargo.toml: {e}"))?;
    let current = workspace_version(&manifest).ok_or("Cargo.toml has no version in [workspace.package]")?;
    let wanted = if wanted == "auto" {
        let (major, ..) = parse_version(&current).ok_or_else(|| format!("can't read the current version {current}"))?;
        let Some(level) = auto_level(&commits_since_last_version(&root)?, major) else {
            println!("Nothing to release: no feat, fix, perf, refactor or breaking commit since the last version.");
            if check {
                std::process::exit(NOT_DUE);
            }
            return Ok(());
        };
        match ci_result(&root, &head)? {
            CiResult::Passed => {}
            other => {
                let why = format!("CI hasn't passed on {} ({other:?}): no release until it has", &head[..7]);
                if check {
                    println!("{why}");
                    std::process::exit(NOT_DUE);
                }
                return Err(why);
            }
        }
        println!("auto: a {level} release (CI passed on {}).", &head[..7]);
        level
    } else {
        wanted
    };
    let next = next_version(&current, wanted)?;
    let tag = format!("v{next}");
    let tag_ref = format!("refs/tags/{tag}");
    if succeeds(&root, "git", &["rev-parse", "--quiet", "--verify", &tag_ref])
        || succeeds(&root, "git", &["ls-remote", "--exit-code", "--tags", "origin", &tag_ref])
    {
        return Err(format!("{tag} exists already"));
    }
    if check {
        println!("A release is due: ScriptFX {current} → {next}.");
        return Ok(());
    }

    let notes = capture(&root, "git-cliff", &["--unreleased", "--tag", &tag, "--strip", "header"])?;
    let notes = match &summary {
        Some(s) => with_summary(&notes, &next, s).ok_or("git-cliff wrote no heading for the version")?,
        None => notes,
    };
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
    let changelog_path = root.join("CHANGELOG.md");
    if changelog_path.exists() {
        exec(&root,"git-cliff", &["--unreleased", "--tag", &tag, "--prepend", "CHANGELOG.md"])?;
    } else {
        exec(&root,"git-cliff", &["--tag", &tag, "--output", "CHANGELOG.md"])?;
    }
    if let Some(s) = &summary {
        let changelog = std::fs::read_to_string(&changelog_path).map_err(|e| format!("CHANGELOG.md: {e}"))?;
        let changelog = with_summary(&changelog, &next, s).ok_or("CHANGELOG.md has no heading for the version")?;
        std::fs::write(&changelog_path, changelog).map_err(|e| format!("CHANGELOG.md: {e}"))?;
    }
    exec(&root,"git", &["add", "Cargo.toml", "Cargo.lock", "CHANGELOG.md"])?;
    exec(&root,"git", &["commit", "--quiet", "-m", &format!("chore(release): {tag}")])?;
    exec(&root,"git", &["tag", "-a", &tag, "-m", &format!("ScriptFX {tag}")])?;
    if push {
        exec(&root,"git", &["push", "--atomic", "origin", "HEAD:refs/heads/main", &tag])?;
        println!("\nPushed {tag}. CI builds the release now (about 15 minutes); it appears under Releases on GitHub.");
    } else {
        println!("\nCommitted and tagged {tag}, not pushed. To publish it: git push --atomic origin HEAD:main {tag}");
    }
    Ok(())
}

/// The subject and body of each commit since the last version tag, merges left out.
fn commits_since_last_version(root: &Path) -> Result<Vec<(String, String)>, String> {
    let range = match capture(root, "git", &["describe", "--tags", "--abbrev=0", "--match", "v[0-9]*"]) {
        Ok(tag) => format!("{tag}..HEAD"),
        Err(_) => "HEAD".to_owned(),
    };
    let log = capture(root, "git", &["log", &range, "--no-merges", "--format=%s%x1f%b%x1e"])?;
    Ok(log
        .split('\x1e')
        .filter_map(|c| c.trim().split_once('\x1f').map(|(s, b)| (s.trim().to_owned(), b.trim().to_owned())))
        .collect())
}

/// The bump the commits ask for (`patch`, `minor`, `major`), or `None`: nothing worth a release.
///
/// A breaking change (`type!:`, or a `BREAKING CHANGE:` line in the body) is `major`, and `minor`
/// while the major version is 0; `feat` is `minor`; `fix`, `perf` and `refactor` are `patch`. Other
/// types (`docs`, `ci`, `build`, `test`, `chore` …) and commits that aren't conventional don't count.
fn auto_level(commits: &[(String, String)], major: u64) -> Option<&'static str> {
    const LEVELS: [&str; 3] = ["patch", "minor", "major"];
    let mut level = None;
    for (subject, body) in commits {
        let Some((kind, breaking)) = conventional(subject, body) else { continue };
        let this = match kind {
            _ if breaking => Some(if major == 0 { 1 } else { 2 }),
            "feat" => Some(1),
            "fix" | "perf" | "refactor" => Some(0),
            _ => None,
        };
        level = level.max(this);
    }
    level.map(|i| LEVELS[i])
}

/// `feat(shell)!: …` → (`feat`, breaking). `None` for a subject that isn't a conventional commit.
fn conventional<'a>(subject: &'a str, body: &str) -> Option<(&'a str, bool)> {
    let (head, _) = subject.split_once(':')?;
    let bang = head.ends_with('!');
    let head = head.strip_suffix('!').unwrap_or(head);
    let kind = match head.split_once('(') {
        Some((kind, scope)) if scope.ends_with(')') => kind,
        Some(_) => return None,
        None => head,
    };
    if kind.is_empty() || !kind.chars().all(|c| c.is_ascii_lowercase()) {
        return None;
    }
    let footer = body.lines().any(|l| l.starts_with("BREAKING CHANGE:") || l.starts_with("BREAKING-CHANGE:"));
    Some((kind, bang || footer))
}

#[derive(Debug)]
enum CiResult {
    Passed,
    Failed,
    Running,
    NoRun,
}

/// How the `Build & release` run of a push of `sha` ended (GitHub CLI).
fn ci_result(root: &Path, sha: &str) -> Result<CiResult, String> {
    let out = capture(
        root,
        "gh",
        &[
            "run", "list", "--workflow", "build.yml", "--event", "push", "--commit", sha, "--limit", "1",
            "--json", "status,conclusion", "--jq", ".[] | .status + \" \" + .conclusion",
        ],
    )
    .map_err(|e| format!("{e}\n(auto needs the GitHub CLI, logged in: gh auth login)"))?;
    Ok(match out.as_str() {
        "" => CiResult::NoRun,
        "completed success" => CiResult::Passed,
        s if s.starts_with("completed") => CiResult::Failed,
        _ => CiResult::Running,
    })
}

/// `text` (a changelog, or one version's notes) with `summary` as a paragraph right under the
/// heading of `version`; `None` if there is no such heading.
fn with_summary(text: &str, version: &str, summary: &str) -> Option<String> {
    let heading = format!("## [{version}]");
    let mut out = String::with_capacity(text.len() + summary.len() + 2);
    let mut done = false;
    for line in text.split_inclusive('\n') {
        out.push_str(line);
        if !done && line.starts_with(&heading) {
            if !line.ends_with('\n') {
                out.push('\n');
            }
            out.push('\n');
            out.push_str(summary.trim());
            out.push('\n');
            done = true;
        }
    }
    done.then_some(out)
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

    fn commits(subjects: &[&str]) -> Vec<(String, String)> {
        subjects.iter().map(|s| (s.to_string(), String::new())).collect()
    }

    #[test]
    fn reads_conventional_commits() {
        assert_eq!(conventional("feat(shell): a window", ""), Some(("feat", false)));
        assert_eq!(conventional("refactor!: patches move", ""), Some(("refactor", true)));
        assert_eq!(conventional("fix(x)!: y", ""), Some(("fix", true)));
        assert_eq!(conventional("fix: y", "why\n\nBREAKING CHANGE: old patches go"), Some(("fix", true)));
        assert_eq!(conventional("Merge pull request #3 from a/b", ""), None);
        assert_eq!(conventional("Update README: typo", ""), None);
        assert_eq!(conventional("feat(oops: no paren", ""), None);
    }

    #[test]
    fn auto_picks_the_bump() {
        assert_eq!(auto_level(&commits(&["docs: a", "ci: b", "chore(release): v0.1.0", "test: c"]), 0), None);
        assert_eq!(auto_level(&commits(&[]), 0), None);
        assert_eq!(auto_level(&commits(&["docs: a", "fix: b"]), 0), Some("patch"));
        assert_eq!(auto_level(&commits(&["perf: a"]), 1), Some("patch"));
        assert_eq!(auto_level(&commits(&["refactor: a"]), 1), Some("patch"));
        assert_eq!(auto_level(&commits(&["fix: a", "feat(x): b"]), 0), Some("minor"));
        // Breaking: minor while 0.x, major from 1.0 on.
        assert_eq!(auto_level(&commits(&["refactor!: a", "fix: b"]), 0), Some("minor"));
        assert_eq!(auto_level(&commits(&["refactor!: a", "fix: b"]), 1), Some("major"));
        assert_eq!(auto_level(&commits(&["feat: a", "docs!: b"]), 2), Some("major"));
    }

    #[test]
    fn puts_the_summary_under_the_heading() {
        let changelog = "# Changelog\n\nIntro.\n\n## [0.2.0] - 2026-12-01\n\n### Added\n\n- a\n\n## [0.1.0] - 2026-11-29\n\n### Added\n\n- b\n";
        let out = with_summary(changelog, "0.2.0", "  Two new patches.\n").unwrap();
        assert_eq!(out, changelog.replace("## [0.2.0] - 2026-12-01\n", "## [0.2.0] - 2026-12-01\n\nTwo new patches.\n"));
        assert_eq!(with_summary(changelog, "0.3.0", "x"), None);
        // A version's notes on their own (git-cliff --strip header), heading without a newline.
        assert_eq!(with_summary("## [0.2.0] - 2026-12-01", "0.2.0", "S").unwrap(), "## [0.2.0] - 2026-12-01\n\nS\n");
    }
}
