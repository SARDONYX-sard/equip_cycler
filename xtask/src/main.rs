//! `cargo xtask` (alias in `.cargo/config.toml`).
//!
//! - `build`: builds the DLL into `build/SKSE/Plugins/`. `build/` is the mod
//!   folder itself (laid out like `Data/`): settings and translations are
//!   tracked there, the DLL/PDB are git-ignored. Other destinations get a
//!   copy of the whole `build/` tree.
//! - `test`: tests the whole workspace (default-members is only the DLL).
//! - `gen-smf`: regenerates the SKSE Menu Framework bindings from the header.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const DLL_CRATE: &str = "equip_cycler";
const MOD_NAME: &str = "EquipCycler";
/// The mod folder, laid out like `Data/`.
const BUILD_DIR: &str = "build";
const SMF_HEADER: &str = "crates/skse_menu_framework/include/SKSEMenuFramework.h";
const SMF_OUTPUT: &str = "crates/skse_menu_framework/src/sys.rs";
/// Mod Organizer 2 mods directory (`--dest-mode mo2`).
const MO2_MODS: &str = "D:/GAME/ModOrganizer Skyrim SE/mods";

const HELP: &str = "Usage: cargo xtask [COMMAND] [OPTIONS]

Commands:
  build    Build the DLL into build/SKSE/Plugins/ (default)
  test     Test the whole workspace (as CI does)
  n-test   Test in parallel with cargo-nextest
  gen-smf  Regenerate skse_menu_framework/src/sys.rs from SKSEMenuFramework.h

Build options:
  --release              Optimized build
  --no-menu-framework    Build without SKSE Menu Framework support
  --dest-mode <MODE>     root (build/ only, default) | mo2 (also copy to MO2 mods)
  --dest <DIR>           Also copy build/ to this Data/-like folder
  -h, --help             Print help
";

#[derive(Default)]
struct BuildArgs {
    release: bool,
    no_menu_framework: bool,
    /// Where to copy `build/` (`None`: nowhere).
    dest: Option<PathBuf>,
}

fn parse_build_args(mut args: pico_args::Arguments) -> Result<BuildArgs> {
    let release = args.contains("--release");
    let no_menu_framework = args.contains("--no-menu-framework");
    let dest_mode: Option<String> = args.opt_value_from_str("--dest-mode").map_err(|e| e.to_string())?;
    let dest: Option<PathBuf> = args.opt_value_from_os_str("--dest", |s| Ok::<_, String>(PathBuf::from(s))).map_err(|e| e.to_string())?;
    let rest = args.finish();
    if !rest.is_empty() {
        return Err(format!("unexpected arguments: {rest:?}

{HELP}"));
    }
    let dest = match (dest, dest_mode.as_deref()) {
        (Some(d), _) => Some(d),
        (None, None | Some("root")) => None,
        (None, Some("mo2")) => Some(Path::new(MO2_MODS).join(MOD_NAME)),
        (None, Some(other)) => return Err(format!("unknown --dest-mode '{other}' (root | mo2)")),
    };
    Ok(BuildArgs { release, no_menu_framework, dest })
}

fn main() -> ExitCode {
    match run_cli() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run_cli() -> Result<()> {
    let mut args = pico_args::Arguments::from_env();
    if args.contains(["-h", "--help"]) {
        print!("{HELP}");
        return Ok(());
    }
    match args.subcommand().map_err(|e| e.to_string())?.as_deref() {
        None | Some("build") => build(parse_build_args(args)?),
        Some("test") => run("cargo", &["test", "--workspace", "--locked"]),
        Some("n-test") => run("cargo", &["nextest", "run", "--workspace", "--locked"]),
        Some("gen-smf") => run("cargo", &["run", "-p", "smf_bindgen", "--locked", "--", SMF_HEADER, SMF_OUTPUT]),
        Some(other) => Err(format!("unknown command '{other}'

{HELP}")),
    }
}

fn build(args: BuildArgs) -> Result<()> {
    let mut cargo_args = vec!["build", "-p", DLL_CRATE, "--locked", "--message-format=json-render-diagnostics"];
    if args.release {
        cargo_args.push("--release");
    }
    if args.no_menu_framework {
        cargo_args.push("--no-default-features");
    }
    let artifacts = cargo_artifacts(&cargo_args)?;

    let build_dir = Path::new(BUILD_DIR);
    let plugin_dir = build_dir.join("SKSE").join("Plugins");
    create_dir(&plugin_dir)?;

    // DLL + PDB (the PDB lets crash loggers resolve addresses).
    for ext in ["dll", "pdb"] {
        let Some(src) = artifacts.iter().find(|p| p.extension().is_some_and(|e| e == ext)) else {
            if ext == "dll" {
                return Err(format!("cargo produced no .{ext} for {DLL_CRATE}"));
            }
            continue;
        };
        let dst = plugin_dir.join(format!("{DLL_CRATE}.{ext}"));
        copy_file(src, &dst)?;
    }

    println!("Mod folder: {}", build_dir.display());
    if let Some(dest) = args.dest {
        create_dir(&dest)?;
        copy_dir(build_dir, &dest)?;
        println!("Copied to: {}", dest.display());
    }
    Ok(())
}

/// Runs `cargo build --message-format=json...` and returns the files of the
/// DLL crate's artifact (works whatever `build.target` / target dir is set).
fn cargo_artifacts(args: &[&str]) -> Result<Vec<PathBuf>> {
    println!("Running: cargo {}", args.join(" "));
    let mut child = Command::new("cargo")
        .args(args)
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to run cargo: {e}"))?;
    let mut files = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let Ok(msg) = serde_json::from_str::<serde_json::Value>(&line) else {
                continue;
            };
            if msg["reason"] == "compiler-artifact" && msg["target"]["name"] == DLL_CRATE {
                files = msg["filenames"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|f| f.as_str().map(PathBuf::from))
                    .collect();
            }
        }
    }
    let status = child.wait().map_err(|e| format!("failed to run cargo: {e}"))?;
    if !status.success() {
        return Err(format!("command failed: cargo {}", args.join(" ")));
    }
    // The PDB is not listed as an artifact; it sits next to the DLL.
    if let Some(dll) = files.iter().find(|p| p.extension().is_some_and(|e| e == "dll")).cloned() {
        let pdb = dll.with_extension("pdb");
        if pdb.exists() && !files.contains(&pdb) {
            files.push(pdb);
        }
    }
    Ok(files)
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    let read_err = |e: std::io::Error| format!("failed to read {}: {e}", from.display());
    for entry in fs::read_dir(from).map_err(read_err)? {
        let entry = entry.map_err(read_err)?;
        let src = entry.path();
        let dst = to.join(entry.file_name());
        if src.is_dir() {
            create_dir(&dst)?;
            copy_dir(&src, &dst)?;
        } else {
            copy_file(&src, &dst)?;
        }
    }
    Ok(())
}

fn run(cmd: &str, args: &[&str]) -> Result<()> {
    println!("Running: {cmd} {}", args.join(" "));
    let status = Command::new(cmd).args(args).status().map_err(|e| format!("failed to run {cmd}: {e}"))?;
    if !status.success() {
        return Err(format!("command failed: {cmd} {}", args.join(" ")));
    }
    Ok(())
}

fn create_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path).map_err(|e| format!("failed to create {}: {e}", path.display()))
}

fn copy_file(from: &Path, to: &Path) -> Result<()> {
    fs::copy(from, to).map(|_| ()).map_err(|e| format!("failed to copy {} to {}: {e}", from.display(), to.display()))
}

type Result<T, E = String> = core::result::Result<T, E>;
