//! The app's build: its icon (Windows), the name of the cargo profile for
//! the dev tools, and — on Windows — `libmpv-2.dll` next to the program, so
//! `cargo run`, `cargo test` and the built `.exe` find it. Where libmpv is,
//! the player's build script works out (`crates/player/build.rs`) and hands
//! on as `DEP_KOI_MPV_DIR`.

use std::path::{Path, PathBuf};

const DLL: &str = "libmpv-2.dll";

fn main() {
    println!("cargo:rerun-if-env-changed=KOI_MPV_DIR");
    // The development build's name, shown in its tag (`dev_tag.rs`): a new
    // name rebuilds the app.
    println!("cargo:rerun-if-env-changed=KOI_BUILD_NAME");
    // Which cargo profile this is ("debug", "perf", "release"), for the dev
    // tools to state next to any number they report. Cargo
    // tells build scripts only "debug" or "release"; the real name is the
    // profile's folder: OUT_DIR is `<build-dir>/<profile>/build/<pkg>-<hash>/out`.
    let out_dir = std::env::var_os("OUT_DIR").map(PathBuf::from);
    // The profile is the folder holding `build/` — counted from the top, not
    // the bottom: newer cargo nests `build/<pkg>/<hash>/out` one deeper than
    // `build/<pkg>-<hash>/out` (the bottom count read "build" as the profile).
    let profile = out_dir
        .as_deref()
        .and_then(|dir| {
            dir.ancestors()
                .find(|folder| folder.file_name().is_some_and(|name| name == "build"))
        })
        .and_then(Path::parent)
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned());
    println!(
        "cargo:rustc-env=KOI_PROFILE={}",
        profile.as_deref().unwrap_or("unknown")
    );
    // Read when the script runs, not baked in with `env!` when it is
    // compiled: the build dir is shared by every worktree
    // and cargo hashes our crates by their place in the workspace, so one
    // compiled script serves them all — `env!` named the worktree that
    // compiled it, and the DLL was copied into that worktree's `target/`.
    let Some(manifest_dir) = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from) else {
        return;
    };
    if let Some(out_dir) = out_dir.as_deref() {
        exe_icon(out_dir);
    }
    // crates/app -> repo root
    let Some(repo_root) = manifest_dir.ancestors().nth(2) else {
        return;
    };
    worktree_env(repo_root);
    // Only Windows ships the DLL beside the program.
    println!("cargo:rerun-if-env-changed=DEP_KOI_MPV_DIR");
    let Some(mpv_dir) = std::env::var_os("DEP_KOI_MPV_DIR").map(PathBuf::from) else {
        return;
    };
    let dll = mpv_dir.join(DLL);
    println!("cargo:rerun-if-changed={}", dll.display());

    let Some(out_dir) = out_dir else {
        return;
    };

    // 1. Into OUT_DIR, declared as a search path: cargo puts search paths
    //    that are inside its own directories on the dynamic-library path for
    //    `cargo run` and `cargo test`, wherever the executables end up.
    copy_if_changed(&dll, &out_dir.join(DLL));
    println!("cargo:rustc-link-search=native={}", out_dir.display());

    // 2. Next to the final executable, for running it directly. OUT_DIR is
    //    `<build-dir>/<profile>/build/<pkg>-<hash>/out`; the executable goes
    //    to `<target-dir>/<profile>/`, and the two directories are not the
    //    same when a shared build-dir is configured — so take the profile's
    //    folder name from OUT_DIR and the target dir from where cargo puts
    //    it by default. (A `--target <triple>` build adds a path component
    //    this does not account for; nothing here uses one.)
    let Some(profile) = profile else {
        return;
    };
    let target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| repo_root.join("target"), PathBuf::from);
    let exe_dir = target_dir.join(profile);
    if std::fs::create_dir_all(&exe_dir).is_ok() {
        copy_if_changed(&dll, &exe_dir.join(DLL));
        installer_icon(&exe_dir);
    }
    // Run again when that copy is missing. This script's last run is shared
    // by every worktree, so without this it copied the DLL for whichever
    // worktree built first and every other one's `koi.exe` died with
    // STATUS_DLL_NOT_FOUND. Cargo keeps a watched path inside the workspace
    // relative to it, so this looks at the worktree building now.
    println!("cargo:rerun-if-changed={}", exe_dir.join(DLL).display());
}

/// Makes the checkout's `.env.worktree` (never committed: `.env.*` is
/// ignored) from the example when it has none. A dev build reads it when
/// it starts (`dev_tag::name`), not here: this script's last run is shared
/// by every worktree, so a value baked in here could be another
/// worktree's.
#[expect(
    clippy::disallowed_methods,
    reason = "a build script, run by cargo: there is no UI thread here"
)]
fn worktree_env(repo_root: &Path) {
    let file = repo_root.join(".env.worktree");
    if !file.exists() && std::fs::copy(repo_root.join(".env.worktree.example"), &file).is_err() {
        let _ = std::fs::write(&file, "KOI_BUILD_NAME=\n");
    }
}

/// Gives the Windows executable the logo as its own icon (what Explorer and
/// a shortcut show): the logo's `icon.ico`, from its own crate, as a
/// resource, compiled by MinGW's `windres` and linked into the program.
/// Without `windres` the build goes on with a warning and the default icon.
#[expect(
    clippy::disallowed_methods,
    reason = "a build script, run by cargo: there is no UI thread here"
)]
fn exe_icon(out_dir: &Path) {
    let windows_gnu = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "gnu");
    if !windows_gnu {
        return;
    }
    let rc = out_dir.join("koi-icon.rc");
    let object = out_dir.join("koi-icon.o");
    let path = koi_brand_icons::KOI_ICO_PATH.replace('\\', "/");
    if std::fs::write(&rc, format!("1 ICON \"{path}\"\n")).is_err() {
        return;
    }
    let compiled = std::process::Command::new("windres")
        .arg(&rc)
        .args(["-O", "coff", "-o"])
        .arg(&object)
        .status();
    match compiled {
        Ok(status) if status.success() => {
            println!("cargo:rustc-link-arg-bins={}", object.display());
        }
        _ => println!(
            "cargo:warning=windres could not compile the app icon; the .exe keeps the default icon"
        ),
    }
}

/// Writes the logo's `icon.ico` beside the program as `koi.ico`: the
/// installer's own icon, which Inno Setup takes only as a file, from the
/// folder it installs from.
#[expect(
    clippy::disallowed_methods,
    reason = "a build script, run by cargo: there is no UI thread here"
)]
fn installer_icon(exe_dir: &Path) {
    let ico = exe_dir.join("koi.ico");
    if std::fs::read(&ico).ok().as_deref() != Some(koi_brand_icons::KOI_ICO) {
        let _ = std::fs::write(&ico, koi_brand_icons::KOI_ICO);
    }
}

/// Copies `from` to `to` unless `to` is already the same size — the file is
/// ~100MB, and overwriting it fails while a running app has it loaded.
#[expect(
    clippy::disallowed_methods,
    reason = "a build script, run by cargo: there is no UI thread here"
)]
fn copy_if_changed(from: &Path, to: &Path) {
    let size = |path: &Path| std::fs::metadata(path).map(|m| m.len()).ok();
    if size(to).is_some() && size(to) == size(from) {
        return;
    }
    // A hard link where the file system allows it: the DLL is ~120 MB, and
    // every build folder of every worktree would otherwise hold a copy.
    let _ = std::fs::remove_file(to);
    if std::fs::hard_link(from, to).is_ok() {
        return;
    }
    if let Err(error) = std::fs::copy(from, to) {
        println!(
            "cargo:warning=failed to copy {DLL} to {}: {error}",
            to.display()
        );
    }
}
