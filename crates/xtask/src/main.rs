//! `cargo xtask bundle scriptfx --release` → target/bundled/ScriptFX.{vst3,clap}
//! `cargo xtask bundle-universal scriptfx --release` → macOS universal (arm64 + x86_64)
//! `cargo xtask release <patch|minor|major|X.Y.Z>` → a new version of ScriptFX (`release.rs`)

mod release;

fn main() -> nice_plug_xtask::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("release") {
        if let Err(e) = release::run(&args[1..]) {
            eprintln!("\nrelease: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    nice_plug_xtask::main()
}
