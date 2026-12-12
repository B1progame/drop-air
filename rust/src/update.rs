//! Updates from GitHub releases. Only 2.x and newer are Rust builds.
//!
//! Windows downloads the installer and starts it. Linux downloads the archive, checks its
//! SHA-256 and replaces the running program (a user install), or installs the .deb through
//! pkexec (a system install), then starts the new version. Flatpak downloads a verified
//! bundle for installation by the host package manager, without escaping the sandbox.

use crate::state::{lock, Store, UpdateStatus, VERSION};
use crate::Ui;
use serde_json::Value;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const RELEASES: &str = "https://api.github.com/repos/B1progame/drop-air/releases?per_page=30";
const TRUSTED: &str = "https://github.com/B1progame/drop-air/";

/// Tests point the updater at a local fake release list.
fn releases_url() -> String {
    std::env::var("DROP_AIR_RELEASES_URL").unwrap_or_else(|_| RELEASES.to_string())
}

fn trusted(url: &str) -> bool {
    url.starts_with(TRUSTED) || std::env::var_os("DROP_AIR_RELEASES_URL").is_some()
}

#[derive(Clone)]
#[cfg_attr(windows, allow(dead_code))]
pub struct Asset {
    url: String,
    name: String,
    size: u64,
    /// Lowercase hex SHA-256 that GitHub reports for the file, when known.
    digest: String,
}

#[cfg_attr(windows, allow(dead_code))]
pub struct Release {
    pub version: String,
    main: Asset,
    /// Linux only: the .deb for system-wide installs.
    deb: Option<Asset>,
}

fn parse_version(value: &str) -> Vec<u64> {
    value.trim_start_matches('v').split('.').map(|part| part.parse().unwrap_or(0)).collect()
}

fn asset_of(a: &Value) -> Option<Asset> {
    let url = a["browser_download_url"].as_str()?.to_string();
    if !trusted(&url) {
        return None;
    }
    Some(Asset {
        name: a["name"].as_str()?.rsplit(['/', '\\']).next()?.to_string(),
        size: a["size"].as_u64().unwrap_or(0),
        digest: a["digest"].as_str().unwrap_or("").trim_start_matches("sha256:").to_lowercase(),
        url,
    })
}

pub fn is_flatpak() -> bool {
    cfg!(target_os = "linux")
        && (std::env::var_os("FLATPAK_ID").is_some() || Path::new("/.flatpak-info").is_file())
}

fn newest_for(releases: &Value, current: &str, flatpak: bool) -> Option<Release> {
    releases
        .as_array()?
        .iter()
        .filter(|r| r["draft"] != true && r["prerelease"] != true)
        .filter_map(|r| {
            let version = r["tag_name"].as_str()?.trim_start_matches('v').to_string();
            let assets = r["assets"].as_array()?;
            let find = |wanted: &dyn Fn(&str) -> bool| assets.iter().find(|a| a["name"].as_str().is_some_and(|n| wanted(&n.to_lowercase()))).and_then(asset_of);
            let (main, deb) = if flatpak {
                let arch = std::env::consts::ARCH;
                (find(&|n| n.contains("linux") && n.contains(arch) && n.ends_with(".flatpak"))?, None)
            } else if cfg!(windows) {
                (find(&|n| n.ends_with(".exe") && n.contains("setup"))?, None)
            } else {
                (find(&|n| n.contains("linux") && n.ends_with(".tar.gz"))?, find(&|n| n.contains("linux") && n.ends_with(".deb")))
            };
            Some(Release { version, main, deb })
        })
        .filter(|r| parse_version(&r.version) > parse_version(current) && parse_version(&r.version)[0] >= 2)
        .max_by_key(|r| parse_version(&r.version))
}

pub fn check() -> Result<Option<Release>, String> {
    let releases: Value = ureq::get(&releases_url())
        .set("User-Agent", "DropAir")
        .set("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(15))
        .call()
        .map_err(|e| e.to_string())?
        .into_json()
        .map_err(|e| e.to_string())?;
    Ok(newest_for(&releases, VERSION, is_flatpak()))
}

fn download(store: &Store, asset: &Asset, target: &Path) -> Result<(), String> {
    let response = ureq::get(&asset.url).set("User-Agent", "DropAir").call().map_err(|e| e.to_string())?;
    let mut reader = response.into_reader();
    let mut file = std::fs::File::create(target).map_err(|e| e.to_string())?;
    let mut buffer = vec![0u8; 256 * 1024];
    let mut done = 0u64;
    loop {
        let read = reader.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read]).map_err(|e| e.to_string())?;
        done += read as u64;
        lock(&store.update).percent = (done * 100 / asset.size.max(1)).min(100) as u8;
    }
    drop(file);
    if asset.size > 0 && done != asset.size {
        return Err("The download was incomplete.".into());
    }
    Ok(())
}

fn update_folder() -> Result<PathBuf, String> {
    let folder = std::env::temp_dir().join("drop-air-update");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    Ok(folder)
}

enum UpdateOutcome {
    Restart,
    Manual(String),
}

#[cfg(windows)]
fn download_and_run(store: &Store) -> Result<UpdateOutcome, String> {
    let release = check()?.ok_or("No update available.")?;
    let target = update_folder()?.join(&release.main.name);
    download(store, &release.main, &target)?;
    crate::shell_open(&target)?;
    Ok(UpdateOutcome::Restart)
}

#[cfg(not(windows))]
fn sha256_hex(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher).map_err(|e| e.to_string())?;
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(not(windows))]
fn verify(asset: &Asset, path: &Path) -> Result<(), String> {
    if !asset.digest.is_empty() && sha256_hex(path)? != asset.digest {
        return Err("The download does not match its checksum.".into());
    }
    Ok(())
}

/// Pulls the `DropAir` program out of the release archive.
#[cfg(not(windows))]
fn extract_program(archive: &Path, to: &Path) -> Result<(), String> {
    let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
    for entry in tar.entries().map_err(|e| e.to_string())? {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path().map_err(|e| e.to_string())?.into_owned();
        if entry.header().entry_type().is_file() && path.file_name().is_some_and(|n| n == "DropAir") {
            let mut out = std::fs::File::create(to).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            return Ok(());
        }
    }
    Err("The archive has no DropAir program.".into())
}

/// Starts the program again once this one has quit and freed its port.
#[cfg(not(windows))]
fn restart_later(exe: &Path) {
    let _ = std::process::Command::new("sh")
        .arg("-c")
        .arg("sleep 2; exec \"$0\" \"$@\"")
        .arg(exe)
        .args(std::env::args().skip(1))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

/// Flatpak owns /app. Save a verified bundle in Downloads; never try apt or host
/// execution. A remote-backed installation can instead update through Discover.
#[cfg(not(windows))]
fn prepare_flatpak(store: &Store, release: &Release) -> Result<UpdateOutcome, String> {
    let asset = &release.main;
    if asset.digest.len() != 64 || !asset.digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("The Flatpak release does not have a valid SHA-256 digest yet. Try again later.".into());
    }
    let downloads = std::env::var_os("DROP_AIR_DOWNLOAD_DIR").map(PathBuf::from)
        .or_else(dirs::download_dir).ok_or("Could not locate the Downloads folder.")?;
    std::fs::create_dir_all(&downloads).map_err(|e| e.to_string())?;
    let staging = update_folder()?.join(&asset.name);
    let result = (|| {
        download(store, asset, &staging)?;
        verify(asset, &staging)?;
        let target = downloads.join(&asset.name);
        // Never overwrite an unrelated file in the user's Downloads directory.
        if target.exists() {
            if sha256_hex(&target)? != asset.digest {
                return Err("A different file with the same name already exists in Downloads. Move it and retry.".into());
            }
        } else {
            let mut input = std::fs::File::open(&staging).map_err(|e| e.to_string())?;
            let mut output = std::fs::OpenOptions::new().write(true).create_new(true)
                .open(&target).map_err(|e| e.to_string())?;
            if let Err(e) = std::io::copy(&mut input, &mut output).and_then(|_| output.sync_all()) {
                drop(output);
                let _ = std::fs::remove_file(&target);
                return Err(e.to_string());
            }
        }
        Ok(UpdateOutcome::Manual(format!(
            "Verified Flatpak saved in Downloads: {}. If your installation has an update repository, use Discover or flatpak update. Otherwise close Drop Air and install this bundle from your host terminal with: flatpak install --user --reinstall \"{}\" (use --system instead for system installations).",
            asset.name, target.display())))
    })();
    let _ = std::fs::remove_file(&staging);
    result
}

#[cfg(not(windows))]
fn download_and_run(store: &Store) -> Result<UpdateOutcome, String> {
    use std::os::unix::fs::PermissionsExt;
    let release = check()?.ok_or("No update available.")?;
    if is_flatpak() {
        return prepare_flatpak(store, &release);
    }
    let exe = std::env::current_exe().and_then(std::fs::canonicalize).map_err(|e| e.to_string())?;
    let folder = update_folder()?;
    // A user install can replace its own program; a system install (/usr/bin) cannot.
    let fresh = exe.with_file_name(".DropAir.new");
    let writable = std::fs::File::create(&fresh).is_ok();
    if writable {
        let archive = folder.join(&release.main.name);
        download(store, &release.main, &archive)?;
        verify(&release.main, &archive)?;
        let result = extract_program(&archive, &fresh).and_then(|_| {
            std::fs::set_permissions(&fresh, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
            // Renaming over a running program is safe on Linux: the old copy keeps running.
            std::fs::rename(&fresh, &exe).map_err(|e| e.to_string())
        });
        let _ = std::fs::remove_file(&fresh);
        let _ = std::fs::remove_file(&archive);
        result?;
        restart_later(&exe);
        return Ok(UpdateOutcome::Restart);
    }
    let _ = std::fs::remove_file(&fresh);
    if let Some(deb) = &release.deb {
        if which("pkexec") {
            let target = folder.join(&deb.name);
            download(store, deb, &target)?;
            verify(deb, &target)?;
            lock(&store.update).message = "Waiting for your permission to install…".into();
            let status = std::process::Command::new("pkexec").args(["apt-get", "install", "-y"]).arg(&target).status().map_err(|e| e.to_string())?;
            let _ = std::fs::remove_file(&target);
            if !status.success() {
                return Err("The installation was cancelled or failed.".into());
            }
            restart_later(&exe);
            return Ok(UpdateOutcome::Restart);
        }
    }
    // No way to install by itself here: show the page with the new files.
    crate::open_with_system(&format!("https://github.com/B1progame/drop-air/releases/tag/{}", release.version)).map_err(|e| e.to_string())?;
    Ok(UpdateOutcome::Manual("Release page opened. Install the matching package manually; Drop Air has not been updated.".into()))
}

#[cfg(not(windows))]
fn which(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
}

pub fn start(store: Arc<Store>, ui: Ui) {
    {
        let mut status = lock(&store.update);
        if status.running {
            return;
        }
        *status = UpdateStatus { running: true, message: "Downloading the update…".into(), ..Default::default() };
    }
    std::thread::spawn(move || match download_and_run(&store) {
        Ok(UpdateOutcome::Restart) => {
            let message = if cfg!(windows) { "Starting the installer…" } else { "Restarting Drop Air…" };
            *lock(&store.update) = UpdateStatus { running: false, percent: 100, message: message.into(), error: String::new() };
            ui.quit_soon();
        }
        Ok(UpdateOutcome::Manual(message)) => {
            *lock(&store.update) = UpdateStatus { running: false, percent: 100, message, error: String::new() };
        }
        Err(error) => {
            *lock(&store.update) = UpdateStatus { running: false, percent: 0, message: format!("Update failed: {error}"), error };
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn flatpak_requires_a_matching_bundle_and_ignores_other_assets() {
        let arch = std::env::consts::ARCH;
        let asset = |name: String| json!({"name": name, "size": 1,
            "browser_download_url": "https://github.com/B1progame/drop-air/releases/download/2.1.0/file"});
        let releases = json!([
            {"tag_name": "2.2.0", "assets": [asset(format!("DropAir-linux-{arch}-2.2.0.tar.gz"))]},
            {"tag_name": "2.1.0", "assets": [asset(format!("DropAir-linux-{arch}-2.1.0.flatpak"))]},
            {"tag_name": "2.0.0", "assets": [asset(format!("DropAir-linux-{arch}-2.0.0.flatpak"))]},
        ]);
        let release = newest_for(&releases, "2.0.0", true).unwrap();
        assert_eq!(release.version, "2.1.0");
        assert!(release.main.name.ends_with(".flatpak"));
        assert!(release.deb.is_none());
        assert!(newest_for(&releases, "2.1.0", true).is_none());
    }

    #[test]
    fn python_releases_are_never_offered_to_rust() {
        let asset = |v: &str| json!([{ "name": if cfg!(windows) { format!("DropAir-Setup-{v}.exe") } else { format!("DropAir-linux-x86_64-{v}.tar.gz") }, "size": 1,
            "browser_download_url": format!("https://github.com/B1progame/drop-air/releases/download/{v}/x.exe") }]);
        let releases = json!([
            { "tag_name": "1.9.0", "assets": asset("1.9.0") },
            { "tag_name": "2.1.0", "assets": asset("2.1.0") },
            { "tag_name": "2.0.5", "assets": asset("2.0.5") },
        ]);
        assert_eq!(newest_for(&releases, "2.0.0", false).unwrap().version, "2.1.0");
        assert!(newest_for(&releases, "2.1.0", false).is_none());
        assert!(newest_for(&releases, "1.0.0", false).unwrap().version.starts_with('2'));
    }
}
