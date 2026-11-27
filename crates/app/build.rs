//! Makes libmpv findable: at link time (its import library) and at run time
//! (`libmpv-2.dll`), from `vendor/mpv/`. A real per-OS packaging story
//! (install location, code-signing, etc.) is docs/05 §5.7 — this is a dev-
//! only shortcut, not that story.
//!
//! `vendor/mpv/` is gitignored, so a git worktree does not have one. Rather
//! than have every worktree copy it, this falls back to the main checkout's
//! (docs/14 §14.8) — a fresh worktree builds and runs with no setup.

use std::path::{Path, PathBuf};

const DLL: &str = "libmpv-2.dll";

fn main() {
    println!("cargo:rerun-if-env-changed=KOI_MPV_DIR");
    // Which cargo profile this is ("debug", "perf", "release"), for the dev
    // tools to state next to any number they report (docs/14 §14.7). Cargo
    // tells build scripts only "debug" or "release"; the real name is the
    // profile's folder: OUT_DIR is `<build-dir>/<profile>/build/<pkg>-<hash>/out`.
    let out_dir = std::env::var_os("OUT_DIR").map(PathBuf::from);
    let profile = out_dir
        .as_deref()
        .and_then(|dir| dir.ancestors().nth(3))
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned());
    println!(
        "cargo:rustc-env=KOI_PROFILE={}",
        profile.as_deref().unwrap_or("unknown")
    );
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if let Some(out_dir) = out_dir.as_deref() {
        exe_icon(&manifest_dir, out_dir);
    }
    // crates/app -> repo root
    let Some(repo_root) = manifest_dir.ancestors().nth(2) else {
        return;
    };
    let Some(mpv_dir) = find_mpv_dir(repo_root) else {
        println!(
            "cargo:warning=no vendor/mpv/{DLL} here or in the main checkout — linking will fail, or video playback (crate::player) at runtime. See docs/05 §5.7."
        );
        return;
    };
    let dll = mpv_dir.join(DLL);
    println!("cargo:rerun-if-changed={}", dll.display());
    // The import library (`libmpv.a`) lives next to the DLL.
    println!("cargo:rustc-link-search=native={}", mpv_dir.display());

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
    }
}

/// Gives the Windows executable the logo as its own icon (what Explorer and
/// a shortcut show): `assets/brand/koi.ico` as a resource, compiled by
/// MinGW's `windres` and linked into the program. Without `windres` the
/// build goes on with a warning and the default icon.
#[expect(
    clippy::disallowed_methods,
    reason = "a build script, run by cargo: there is no UI thread here"
)]
fn exe_icon(manifest_dir: &Path, out_dir: &Path) {
    let windows_gnu = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "gnu");
    if !windows_gnu {
        return;
    }
    let ico = manifest_dir.join("assets").join("brand").join("koi.ico");
    println!("cargo:rerun-if-changed={}", ico.display());
    let rc = out_dir.join("koi-icon.rc");
    let object = out_dir.join("koi-icon.o");
    let path = ico.display().to_string().replace('\\', "/");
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

/// Where libmpv is: `KOI_MPV_DIR` if set, else this checkout's
/// `vendor/mpv`, else — in a git worktree — the main checkout's.
#[expect(
    clippy::disallowed_methods,
    reason = "a build script, run by cargo: there is no UI thread here"
)]
fn find_mpv_dir(repo_root: &Path) -> Option<PathBuf> {
    let has_dll = |dir: &Path| dir.join(DLL).exists();
    if let Some(dir) = std::env::var_os("KOI_MPV_DIR").map(PathBuf::from)
        && has_dll(&dir)
    {
        return Some(dir);
    }
    let local = repo_root.join("vendor").join("mpv");
    if has_dll(&local) {
        return Some(local);
    }
    // In a worktree `.git` is a file, not a folder:
    //   gitdir: <main checkout>/.git/worktrees/<name>
    let dot_git = std::fs::read_to_string(repo_root.join(".git")).ok()?;
    let git_dir = PathBuf::from(dot_git.trim().strip_prefix("gitdir:")?.trim());
    let main_checkout = git_dir
        .ancestors()
        .find(|dir| dir.file_name().is_some_and(|name| name == ".git"))?
        .parent()?;
    let shared = main_checkout.join("vendor").join("mpv");
    has_dll(&shared).then_some(shared)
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
    if let Err(error) = std::fs::copy(from, to) {
        println!(
            "cargo:warning=failed to copy {DLL} to {}: {error}",
            to.display()
        );
    }
}
