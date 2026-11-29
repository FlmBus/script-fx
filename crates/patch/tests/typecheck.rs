//! Type-checks the bundled patches against `patches/.types/scriptfx.d.luau` with
//! `luau-lsp analyze` (strict mode via `patches/.luaurc`). This also keeps the
//! definitions file honest: it has to describe what the patches actually use.
//! Skipped when `luau-lsp` isn't installed (`mise install`, see mise.toml), except where
//! `SCRIPTFX_REQUIRE_LUAU_LSP` is set (CI): there that is a failure.

use std::path::{Path, PathBuf};
use std::process::Command;

fn luau_lsp() -> Option<PathBuf> {
    let candidates = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .chain(std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/bin")));
    candidates.map(|d| d.join("luau-lsp")).find(|p| p.is_file())
}

#[test]
fn bundled_patches_type_check() {
    let Some(bin) = luau_lsp() else {
        assert!(std::env::var_os("SCRIPTFX_REQUIRE_LUAU_LSP").is_none(), "luau-lsp not found (mise install, see mise.toml)");
        eprintln!("luau-lsp not installed (mise install), skipping the type check");
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let mut files = Vec::new();
    // Factory patches, the test patches and the DSP test fixtures (which use every block).
    let roots = [root.join("patches"), root.join("test-patches"), root.join("crates/dsp/tests/fixtures")];
    fn luau_files(dir: &std::path::Path, root: &std::path::Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let path = e.path();
            if path.is_dir() {
                luau_files(&path, root, out); // e.g. ui/ modules
            } else if path.extension().is_some_and(|x| x == "luau") {
                out.push(path.strip_prefix(root).unwrap().to_path_buf());
            }
        }
    }
    for dir in roots.iter().flat_map(|r| patch::discover(r)) {
        luau_files(&dir, &root, &mut files);
    }
    assert!(files.len() >= 7, "found {files:?}");
    let out = Command::new(bin)
        .current_dir(&root)
        .args(["analyze", "--platform=standard", "--defs=@scriptfx=patches/.types/scriptfx.d.luau"])
        .args(&files)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    let problems: Vec<&str> = text.lines().filter(|l| !l.starts_with("[INFO]")).collect();
    assert!(problems.is_empty() && out.status.success(), "luau-lsp analyze:\n{}", problems.join("\n"));
}
