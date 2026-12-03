//! Makes libmpv findable when anything that uses the player is linked
//! (docs/05 §5.7). `libmpv2-sys` only asks for `mpv`; where it is depends on
//! the system:
//!
//! - **Windows** — `vendor/mpv/<arch>/` (or `vendor/mpv/` for `x86_64`), put
//!   there by `cargo xtask setup`; `KOI_MPV_DIR` overrides it. In a git
//!   worktree, which has no `vendor/`, the main checkout's is used (one
//!   compiled script serves every worktree: docs/14 §14.8). The
//!   folder is handed to the app's build script (`links = "koi-mpv"` →
//!   `DEP_KOI_MPV_DIR`), which puts the DLL next to the program.
//! - **Linux and macOS** — the system's libmpv (`apt install libmpv-dev`,
//!   `brew install mpv`), found through `pkg-config`.

use std::path::{Path, PathBuf};
use std::process::Command;

const DLL: &str = "libmpv-2.dll";

fn main() {
    println!("cargo:rerun-if-env-changed=KOI_MPV_DIR");
    println!("cargo:rerun-if-changed=build.rs");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if os == "windows" {
        windows(&arch);
    } else {
        pkg_config();
    }
}

fn windows(arch: &str) {
    // Read when the script runs, not baked in with `env!`: one compiled
    // script serves every worktree (the shared build dir, docs/14 §14.8),
    // and `env!` named the worktree that compiled it.
    let Some(manifest_dir) = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from) else {
        return;
    };
    // crates/player -> the repository
    let Some(repo_root) = manifest_dir.ancestors().nth(2) else {
        return;
    };
    // Look again when libmpv is put in place or updated (`cargo xtask
    // setup`) — a folder's time changes when a file is added to it. Only
    // folders that are there: a watched path that is missing counts as
    // changed on every build, which in a worktree (no `vendor/`, it uses the
    // main checkout's) rebuilt the player and the app every time.
    let vendor = repo_root.join("vendor").join("mpv");
    for folder in [vendor.join(arch), vendor.clone()] {
        if folder.is_dir() {
            println!("cargo:rerun-if-changed={}", folder.display());
        }
    }
    let Some(dir) = find_mpv_dir(repo_root, arch) else {
        // Missing, so looked at again on every build until setup is run;
        // nothing links before then anyway.
        println!(
            "cargo:rerun-if-changed={}",
            vendor.join(arch).join(DLL).display()
        );
        println!(
            "cargo:warning=libmpv for {arch} is not in vendor/mpv: run `cargo xtask setup` (docs/14). Linking will fail."
        );
        return;
    };
    println!("cargo:rerun-if-changed={}", dir.join(DLL).display());
    // The import library (`libmpv.dll.a` / `libmpv.a`) is beside the DLL.
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:dir={}", dir.display());
    // A copy in OUT_DIR, declared as a search path: cargo puts search paths
    // inside its own folders on the DLL path when it runs tests, so the
    // player's tests (and anything else cargo runs) find it without `PATH`.
    if let Some(out_dir) = std::env::var_os("OUT_DIR").map(PathBuf::from) {
        copy_if_changed(&dir.join(DLL), &out_dir.join(DLL));
        println!("cargo:rustc-link-search=native={}", out_dir.display());
    }
}

/// Copies `from` to `to` unless `to` is already the same size — the file is
/// ~100MB, and overwriting it fails while a running program has it loaded.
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

/// Where libmpv for `arch` is: `KOI_MPV_DIR`, else `vendor/mpv/<arch>/`
/// (or `vendor/mpv/` for `x86_64`), here or in the main checkout.
#[expect(
    clippy::disallowed_methods,
    reason = "a build script, run by cargo: there is no UI thread here"
)]
fn find_mpv_dir(repo_root: &Path, arch: &str) -> Option<PathBuf> {
    let has_dll = |dir: &Path| dir.join(DLL).exists();
    if let Some(dir) = std::env::var_os("KOI_MPV_DIR").map(PathBuf::from)
        && has_dll(&dir)
    {
        return Some(dir);
    }
    let in_checkout = |root: &Path| {
        let vendor = root.join("vendor").join("mpv");
        let candidates = [
            Some(vendor.join(arch)),
            (arch == "x86_64").then(|| vendor.clone()),
        ];
        candidates.into_iter().flatten().find(|dir| has_dll(dir))
    };
    if let Some(dir) = in_checkout(repo_root) {
        return Some(dir);
    }
    // In a worktree `.git` is a file, not a folder:
    //   gitdir: <main checkout>/.git/worktrees/<name>
    let dot_git = std::fs::read_to_string(repo_root.join(".git")).ok()?;
    let git_dir = PathBuf::from(dot_git.trim().strip_prefix("gitdir:")?.trim());
    let main_checkout = git_dir
        .ancestors()
        .find(|dir| dir.file_name().is_some_and(|name| name == ".git"))?
        .parent()?;
    in_checkout(main_checkout)
}

/// The system's libmpv through `pkg-config`: its library folders, if any are
/// outside the linker's own (Homebrew's are).
#[expect(
    clippy::disallowed_methods,
    reason = "a build script, run by cargo: there is no UI thread here"
)]
fn pkg_config() {
    let output = Command::new("pkg-config")
        .args(["--libs-only-L", "mpv"])
        .output();
    match output {
        Ok(output) if output.status.success() => {
            let flags = String::from_utf8_lossy(&output.stdout);
            for dir in flags
                .split_whitespace()
                .filter_map(|flag| flag.strip_prefix("-L"))
            {
                println!("cargo:rustc-link-search=native={dir}");
            }
        }
        _ => println!(
            "cargo:warning=pkg-config can't find mpv: install libmpv (Debian/Ubuntu: `sudo apt install libmpv-dev`, Fedora: `sudo dnf install mpv-libs-devel`, macOS: `brew install mpv`), or run `cargo xtask setup`."
        ),
    }
}
