//! Copies `vendor/mpv/libmpv-2.dll` next to the built binary so the app (and
//! `cargo test`) can find it at runtime. A real per-OS packaging story
//! (install location, code-signing, etc.) is docs/05 §5.7 — this is a dev-
//! only shortcut, not that story. Machine-specific in spirit (depends on
//! `vendor/mpv/` existing — see `.cargo/config.toml`), but at least
//! reproducible across `cargo build`/`cargo test` invocations on this
//! checkout, unlike a manual copy.

use std::path::{Path, PathBuf};

#[expect(
    clippy::disallowed_methods,
    reason = "a build script, run by cargo: there is no UI thread here"
)]
fn main() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // crates/app -> repo root -> vendor/mpv
    let Some(repo_root) = manifest_dir.ancestors().nth(2) else {
        return;
    };
    let dll = repo_root.join("vendor").join("mpv").join("libmpv-2.dll");
    if !dll.exists() {
        println!(
            "cargo:warning=vendor/mpv/libmpv-2.dll not found — video playback (crate::player) will fail at runtime. See docs/05 §5.7."
        );
        return;
    }

    // OUT_DIR is target/<profile>/build/<pkg>-<hash>/out; walk up 3 to
    // target/<profile>/, where the test/bin executables actually live.
    let Ok(out_dir) = std::env::var("OUT_DIR") else {
        return;
    };
    let Some(profile_dir) = Path::new(&out_dir).ancestors().nth(3) else {
        return;
    };
    let dest = profile_dir.join("libmpv-2.dll");
    if let Err(error) = std::fs::copy(&dll, &dest) {
        println!(
            "cargo:warning=failed to copy libmpv-2.dll to {}: {error}",
            dest.display()
        );
    }

    println!("cargo:rerun-if-changed={}", dll.display());
}
