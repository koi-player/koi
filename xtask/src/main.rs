//! Koi's development tasks, run with `cargo run -p xtask -- <task>`:
//!
//! - `setup` — gets and checks what building Koi needs on this machine
//!   (docs/14 §14.1). On Windows it downloads the pinned libmpv build into
//!   `vendor/mpv/<arch>/` and checks for the MinGW C compiler; on Linux and
//!   macOS it checks for the system's libmpv and a C compiler. Whatever is
//!   missing, it says how to install. CI runs it too, so the libmpv pin lives
//!   here only.
//! - `licenses` — lists every crate that ships inside Koi (what `koi` uses,
//!   not dev or build tools) with its version, licence and repository, into
//!   `crates/app/assets/third-party.tsv` (Settings → About →
//!   Acknowledgements) and `packaging/windows/THIRD-PARTY-NOTICES.txt`. Run
//!   it after changing dependencies.
//! - `clean` — removes old builds from the shared build folder and the
//!   `target/` of idle worktrees (`clean.rs`). A Claude Code hook runs it
//!   when a session starts.
//!
//! A Rust program rather than a script, so it runs the same everywhere
//! (ADR-0007: no scripts).

#![allow(
    clippy::disallowed_methods,
    reason = "a command-line tool: it waits on the network and the disk by design"
)]

mod clean;

use std::fmt::Write as _;
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// The libmpv build Koi is developed against and ships, per architecture:
/// shinchiro's mpv-winbuild-cmake dev package. Bumping it: change the URL and
/// SHA-256 together (`gh api repos/shinchiro/mpv-winbuild-cmake/releases`
/// lists each asset's digest), and the release in
/// `packaging/windows/THIRD-PARTY-NOTICES.txt`.
const LIBMPV: &[(&str, &str, &str)] = &[(
    "x86_64",
    "https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261111/mpv-dev-x86_64-20261111-git-bcde6b93cc.7z",
    "273c079b11ea5575822f972756f4c9a71149a5c10130353abeb8586738938452",
)];

const DLL: &str = "libmpv-2.dll";
const IMPORT_LIB: &str = "libmpv.dll.a";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("setup") => {}
        Some("licenses") => {
            return match licenses() {
                Ok(count) => {
                    println!("✓ {count} crates listed");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("! licenses: {error}");
                    ExitCode::FAILURE
                }
            };
        }
        Some("clean") => {
            return match clean::run() {
                Ok(removed) => {
                    println!("✓ {removed} old build folders removed");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("! clean: {error}");
                    ExitCode::FAILURE
                }
            };
        }
        _ => {
            eprintln!(
                "usage: cargo run -p xtask -- setup [--arch x86_64|aarch64] | licenses | clean"
            );
            return ExitCode::FAILURE;
        }
    }
    let arch = args
        .iter()
        .position(|arg| arg == "--arch")
        .and_then(|i| args.get(i + 1))
        .map_or(std::env::consts::ARCH, String::as_str);
    if setup(arch) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Everything a build needs; `false` if something is missing.
fn setup(arch: &str) -> bool {
    println!("Koi setup ({}, {arch})", std::env::consts::OS);
    let mut ready = true;
    if cfg!(windows) {
        ready &= libmpv_windows(arch);
        ready &= found(
            "a C compiler (gcc, for the TLS library)",
            "gcc",
            &["--version"],
            "winget install --id BrechtSanders.WinLibs.POSIX.UCRT -e  (then open a new terminal)",
        );
        if !found(
            "windres (for the app's icon)",
            "windres",
            &["--version"],
            "it comes with WinLibs, above",
        ) {
            println!("  (optional: without it the .exe has the default icon)");
        }
        let host = output("rustc", &["-vV"]).unwrap_or_default();
        if !host.contains("host: x86_64-pc-windows-gnu")
            && !host.contains("host: aarch64-pc-windows-gnullvm")
        {
            println!("! Rust's default host is not the GNU toolchain Koi builds with (ADR-0003):");
            println!(
                "    rustup set default-host x86_64-pc-windows-gnu && rustup toolchain install"
            );
            ready = false;
        }
    } else {
        let install = if cfg!(target_os = "macos") {
            "brew install mpv pkg-config"
        } else {
            "Debian/Ubuntu: sudo apt install libmpv-dev pkg-config · Fedora: sudo dnf install mpv-libs-devel pkgconf"
        };
        // `--modversion`, not `--exists`: pkgconf's `--exists` also checks
        // every library mpv's own file lists, and Homebrew keeps some of
        // them outside the shared pkg-config folder, so an installed mpv
        // read as missing.
        ready &= found(
            "libmpv (through pkg-config)",
            "pkg-config",
            &["--modversion", "mpv"],
            install,
        );
        ready &= found(
            "a C compiler",
            "cc",
            &["--version"],
            if cfg!(target_os = "macos") {
                "xcode-select --install"
            } else {
                "sudo apt install build-essential (or your system's equivalent)"
            },
        );
    }
    if ready {
        println!("Ready: `cargo run -p koi` builds and starts Koi.");
    } else {
        println!("Install what is missing above, then run this again.");
    }
    ready
}

/// Whether `program args` runs and succeeds; prints what was checked, and
/// `install` if not.
fn found(what: &str, program: &str, args: &[&str], install: &str) -> bool {
    let ok = Command::new(program)
        .args(args)
        .output()
        .is_ok_and(|output| output.status.success());
    if ok {
        println!("✓ {what}");
    } else {
        println!("! {what}: not found. Install: {install}");
    }
    ok
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// libmpv for `arch` in `vendor/mpv/<arch>/`: already there, or downloaded,
/// checked and unpacked.
fn libmpv_windows(arch: &str) -> bool {
    let root = repo_root();
    let dir = root.join("vendor").join("mpv").join(arch);
    let legacy = root.join("vendor").join("mpv");
    if dir.join(DLL).exists() || (arch == "x86_64" && legacy.join(DLL).exists()) {
        println!("✓ libmpv ({arch})");
        return true;
    }
    let Some(&(_, url, sha256)) = LIBMPV.iter().find(|(a, _, _)| *a == arch) else {
        println!("! libmpv: no build is pinned for {arch} yet");
        return false;
    };
    println!("… downloading libmpv ({arch}) — about 30 MB");
    match download(url, sha256).and_then(|archive| unpack(&archive, &dir)) {
        Ok(()) => {
            println!("✓ libmpv ({arch}) → {}", dir.display());
            true
        }
        Err(error) => {
            println!("! libmpv: {error}");
            false
        }
    }
}

/// Where the notices' list of crates starts; everything after it is
/// written by [`licenses`].
const CRATES_HEADING: &str = "Rust crates";

/// Lists the crates that ship in Koi: `koi`'s normal dependencies, followed
/// down the resolved graph (every platform's), without the workspace's own.
/// Returns how many.
fn licenses() -> Result<usize, String> {
    use serde_json::Value;
    use std::collections::{BTreeSet, HashMap, HashSet};

    let root = repo_root();
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let out = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--locked"])
        .current_dir(&root)
        .output()
        .map_err(|error| format!("can't run cargo metadata ({error})"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    let meta: Value = serde_json::from_slice(&out.stdout)
        .map_err(|error| format!("can't read cargo metadata ({error})"))?;
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let packages: HashMap<String, &Value> = meta["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|package| (text(&package["id"]), package))
        .collect();
    let workspace: HashSet<String> = meta["workspace_members"]
        .as_array()
        .into_iter()
        .flatten()
        .map(text)
        .collect();
    let nodes: HashMap<String, &Value> = meta["resolve"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|node| (text(&node["id"]), node))
        .collect();
    let koi = workspace
        .iter()
        .find(|id| packages.get(*id).is_some_and(|p| p["name"] == "koi"))
        .ok_or("no koi package in the workspace")?;

    let mut seen = HashSet::from([koi.clone()]);
    let mut queue = vec![koi.clone()];
    while let Some(id) = queue.pop() {
        let deps = nodes.get(&id).and_then(|node| node["deps"].as_array());
        for dep in deps.into_iter().flatten() {
            // Normal dependencies only: a dev or build one doesn't ship.
            let normal = dep["dep_kinds"]
                .as_array()
                .is_some_and(|kinds| kinds.iter().any(|kind| kind["kind"].is_null()));
            let pkg = text(&dep["pkg"]);
            if normal && seen.insert(pkg.clone()) {
                queue.push(pkg);
            }
        }
    }

    let rows: BTreeSet<(String, String, String, String)> = seen
        .iter()
        .filter(|id| !workspace.contains(*id))
        .filter_map(|id| packages.get(id))
        .map(|p| {
            let license = match p["license"].as_str() {
                Some(license) => license.to_owned(),
                None => "see its licence file".to_owned(),
            };
            let link = p["repository"]
                .as_str()
                .or_else(|| p["homepage"].as_str())
                .unwrap_or_default()
                .to_owned();
            (text(&p["name"]), text(&p["version"]), license, link)
        })
        .collect();

    // Writing to a `String` can't fail.
    let mut tsv = String::new();
    for (name, version, license, link) in &rows {
        let _ = writeln!(tsv, "{name}\t{version}\t{license}\t{link}");
    }
    let tsv_path = root.join("crates/app/assets/third-party.tsv");
    fs::write(&tsv_path, tsv)
        .map_err(|error| format!("can't write {} ({error})", tsv_path.display()))?;

    let notices_path = root.join("packaging/windows/THIRD-PARTY-NOTICES.txt");
    let notices = fs::read_to_string(&notices_path)
        .map_err(|error| format!("can't read {} ({error})", notices_path.display()))?;
    let head = notices
        .find(CRATES_HEADING)
        .map_or(notices.as_str(), |at| &notices[..at]);
    let mut list = format!(
        "{head}{CRATES_HEADING}\n  Koi is built from these open-source Rust crates, each under its own\n  licence (written by `cargo run -p xtask -- licenses`).\n\n"
    );
    for (name, version, license, link) in &rows {
        let _ = writeln!(list, "  {name} {version} - {license} - {link}");
    }
    fs::write(&notices_path, list)
        .map_err(|error| format!("can't write {} ({error})", notices_path.display()))?;
    Ok(rows.len())
}

/// The repository: `xtask/` is one folder down from it.
fn repo_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .map_or(manifest.clone(), Path::to_path_buf)
}

/// Downloads `url` and checks it against `sha256` (hex).
fn download(url: &str, sha256: &str) -> Result<Vec<u8>, String> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let client = reqwest::blocking::Client::builder()
        .user_agent("koi-xtask")
        .timeout(std::time::Duration::from_mins(15))
        .build()
        .map_err(|error| format!("can't make an HTTP client ({error})"))?;
    let mut response = client
        .get(url)
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|error| format!("download failed ({error})"))?;
    let mut bytes = Vec::new();
    response
        .read_to_end(&mut bytes)
        .map_err(|error| format!("download broke off ({error})"))?;
    let digest = ring::digest::digest(&ring::digest::SHA256, &bytes);
    let hex = digest.as_ref().iter().fold(String::new(), |mut hex, byte| {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
        hex
    });
    if hex != sha256 {
        return Err(format!(
            "the download's checksum is {hex}, not the pinned {sha256}"
        ));
    }
    Ok(bytes)
}

/// Unpacks the DLL and its import library from the `.7z` into `dir` (the
/// import library also as `libmpv.a`, the name the linker looks for first).
fn unpack(archive: &[u8], dir: &Path) -> Result<(), String> {
    let scratch = std::env::temp_dir().join(format!("koi-libmpv-{}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    sevenz_rust2::decompress(std::io::Cursor::new(archive), &scratch)
        .map_err(|error| format!("can't unpack it ({error})"))?;
    let find = |name: &str| {
        find_file(&scratch, name).ok_or_else(|| format!("{name} is not in the archive"))
    };
    let dll = find(DLL)?;
    let lib = find(IMPORT_LIB)?;
    fs::create_dir_all(dir).map_err(|error| format!("can't make {} ({error})", dir.display()))?;
    for (from, to) in [(&dll, DLL), (&lib, IMPORT_LIB), (&lib, "libmpv.a")] {
        fs::copy(from, dir.join(to)).map_err(|error| format!("can't write {to} ({error})"))?;
    }
    let _ = fs::remove_dir_all(&scratch);
    Ok(())
}

fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_file(&path, name) {
                return Some(found);
            }
        } else if path.file_name().is_some_and(|file| file == name) {
            return Some(path);
        }
    }
    None
}
