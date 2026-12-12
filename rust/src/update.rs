//! Updates from GitHub releases (and, for Flatpak, from the Flatpak repository).
//!
//! Every kind of installation updates its own way and only ever downloads the file made for
//! it. A download is only installed when its size and SHA-256 match what GitHub reports.
//! Success is reported only after the new program is really in place.

use crate::state::{lock, Store, UpdateStatus, VERSION};
use crate::Ui;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const RELEASES: &str = "https://api.github.com/repos/B1progame/drop-air/releases?per_page=30";
const TRUSTED: &str = "https://github.com/B1progame/drop-air/";
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
const CACHE_FOR: Duration = Duration::from_secs(10 * 60);

/// Tests point the updater at a local fake release list.
fn test_url() -> Option<String> {
    std::env::var("DROP_AIR_RELEASES_URL").ok()
}

fn trusted(url: &str) -> bool {
    url.starts_with(TRUSTED) || test_url().is_some_and(|base| base.starts_with("http://127.0.0.1:") && url.starts_with("http://127.0.0.1:"))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Install {
    WindowsSetup,
    WindowsPortable,
    LinuxPortable,
    LinuxDeb,
    Flatpak,
    Unsupported,
}

impl Install {
    pub fn name(self) -> &'static str {
        match self {
            Install::WindowsSetup => "windows-setup",
            Install::WindowsPortable => "windows-portable",
            Install::LinuxPortable => "linux-portable",
            Install::LinuxDeb => "linux-deb",
            Install::Flatpak => "flatpak",
            Install::Unsupported => "unsupported",
        }
    }

    /// The exact release file for this installation. Only x86-64 builds exist.
    pub fn asset_name(self, version: &str, arch: &str) -> Option<String> {
        if arch != "x86_64" {
            return None;
        }
        Some(match self {
            Install::WindowsSetup => format!("DropAir-Setup-{version}.exe"),
            Install::WindowsPortable => format!("DropAir-{version}-portable.zip"),
            Install::LinuxPortable => format!("DropAir-linux-x86_64-{version}.tar.gz"),
            Install::LinuxDeb => format!("DropAir-linux-x86_64-{version}.deb"),
            Install::Flatpak => format!("DropAir-linux-x86_64-{version}.flatpak"),
            Install::Unsupported => return None,
        })
    }

    /// Can be installed without asking for anything, so automatic installing is possible.
    pub fn silent(self) -> bool {
        matches!(self, Install::WindowsPortable | Install::LinuxPortable | Install::Flatpak)
    }
}

fn classify(windows: bool, portable_marker: bool, flatpak: bool, program: &Path, folder_writable: bool) -> Install {
    if windows {
        return if portable_marker { Install::WindowsPortable } else { Install::WindowsSetup };
    }
    if flatpak {
        Install::Flatpak
    } else if program.starts_with("/usr") && !program.starts_with("/usr/local") {
        Install::LinuxDeb
    } else if folder_writable {
        Install::LinuxPortable
    } else {
        Install::Unsupported
    }
}

fn program_path() -> Result<PathBuf, String> {
    std::env::current_exe().and_then(std::fs::canonicalize).map_err(|e| e.to_string())
}

pub fn install_type() -> Install {
    // Tests can pretend to be another kind of installation, but only with a fake release list.
    if test_url().is_some() {
        match std::env::var("DROP_AIR_INSTALL_TYPE").as_deref() {
            Ok("linux-deb") => return Install::LinuxDeb,
            Ok("linux-portable") => return Install::LinuxPortable,
            Ok("windows-portable") => return Install::WindowsPortable,
            Ok("windows-setup") => return Install::WindowsSetup,
            Ok("unsupported") => return Install::Unsupported,
            _ => {}
        }
    }
    let Ok(program) = program_path() else { return Install::Unsupported };
    let folder = program.parent().unwrap_or(Path::new("."));
    let flatpak = Path::new("/.flatpak-info").exists();
    let writable = !cfg!(windows) && !flatpak && {
        let probe = folder.join(".dropair-write-test");
        let ok = std::fs::File::create(&probe).is_ok();
        let _ = std::fs::remove_file(probe);
        ok
    };
    classify(cfg!(windows), folder.join("portable.mode").is_file(), flatpak, &program, writable)
}

#[derive(Clone, Debug)]
pub struct Asset {
    url: String,
    name: String,
    size: u64,
    /// Lowercase hex SHA-256 that GitHub reports for the file.
    digest: String,
}

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub notes: String,
    asset: Asset,
}

fn parse_version(value: &str) -> Vec<u64> {
    value.trim_start_matches('v').split('.').map(|part| part.parse().unwrap_or(0)).collect()
}

/// A finished upload with a known size and checksum; anything else is not offered.
fn asset_of(a: &Value) -> Option<Asset> {
    let url = a["browser_download_url"].as_str()?.to_string();
    let digest = a["digest"].as_str()?.trim_start_matches("sha256:").to_lowercase();
    let size = a["size"].as_u64().filter(|size| *size > 0)?;
    if !trusted(&url) || digest.len() != 64 || a["state"].as_str().is_some_and(|s| s != "uploaded") {
        return None;
    }
    Some(Asset { name: a["name"].as_str()?.to_string(), size, digest, url })
}

/// The newest published 2.x-or-later release that has the file for this installation.
fn newest(releases: &Value, current: &str, install: Install, arch: &str) -> Option<Release> {
    releases
        .as_array()?
        .iter()
        .filter(|r| r["draft"] != true && r["prerelease"] != true)
        .filter_map(|r| {
            let version = r["tag_name"].as_str()?.trim_start_matches('v').to_string();
            // The version becomes part of a file name.
            if !version.chars().all(|c| c.is_ascii_digit() || c == '.') {
                return None;
            }
            let wanted = install.asset_name(&version, arch)?;
            let asset = r["assets"].as_array()?.iter().find(|a| a["name"].as_str() == Some(&wanted)).and_then(asset_of)?;
            Some(Release { notes: r["body"].as_str().unwrap_or("").chars().take(4000).collect(), version, asset })
        })
        .filter(|r| parse_version(&r.version) > parse_version(current) && parse_version(&r.version).first() >= Some(&2))
        .max_by_key(|r| parse_version(&r.version))
}

struct Cached {
    at: Instant,
    etag: String,
    releases: Value,
}

static CACHE: Mutex<Option<Cached>> = Mutex::new(None);

fn explain(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(code @ (403 | 429), response) => {
            let wait = response
                .header("x-ratelimit-reset")
                .and_then(|v| v.parse::<u64>().ok())
                .map(|reset| reset.saturating_sub(crate::state::now()) / 60 + 1);
            match wait {
                Some(minutes) if minutes < 120 => format!("GitHub limits how often it can be asked. Try again in {minutes} minutes."),
                _ => format!("GitHub refused the request ({code}). Try again later."),
            }
        }
        ureq::Error::Status(code, _) => format!("GitHub is not available right now ({code}). Try again later."),
        ureq::Error::Transport(_) => "GitHub could not be reached. Check the internet connection and try again.".into(),
    }
}

/// The release list, asked for at most every ten minutes unless `force` is set.
fn fetch(force: bool) -> Result<Value, String> {
    let mut cache = lock(&CACHE);
    if let Some(cached) = cache.as_ref() {
        if !force && cached.at.elapsed() < CACHE_FOR {
            return Ok(cached.releases.clone());
        }
    }
    let url = test_url().unwrap_or_else(|| RELEASES.to_string());
    let mut request = ureq::get(&url)
        .set("User-Agent", "DropAir")
        .set("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(15));
    // An unchanged list does not count against GitHub's limit.
    if let Some(cached) = cache.as_ref() {
        request = request.set("If-None-Match", &cached.etag);
    }
    let response = request.call().map_err(explain)?;
    if response.status() == 304 {
        let cached = cache.as_mut().ok_or("GitHub sent an empty answer.")?;
        cached.at = Instant::now();
        return Ok(cached.releases.clone());
    }
    let etag = response.header("etag").unwrap_or("").to_string();
    let releases: Value = response.into_json().map_err(|_| "GitHub sent an answer that could not be read.".to_string())?;
    *cache = Some(Cached { at: Instant::now(), etag, releases: releases.clone() });
    Ok(releases)
}

pub fn check(store: &Store, force: bool) -> Result<Option<Release>, String> {
    let found = newest(&fetch(force)?, VERSION, install_type(), std::env::consts::ARCH);
    *lock(&store.update_found) = found.as_ref().map(|r| r.version.clone());
    Ok(found)
}

/// What the settings page shows after a check.
pub fn info(store: &Store, force: bool) -> Result<Value, String> {
    let install = install_type();
    let found = check(store, force)?;
    let message = match &found {
        Some(release) => format!("Version {} is available.", release.version),
        None if install == Install::Unsupported => "This copy cannot update itself. Get new versions from the release page.".into(),
        None => "Drop Air is up to date.".into(),
    };
    Ok(json!({
        "update_available": found.is_some(),
        "message": message,
        "current_version": VERSION,
        "latest_version": found.as_ref().map(|r| r.version.clone()),
        "notes": found.as_ref().map(|r| r.notes.clone()),
        "size": found.as_ref().map(|r| r.asset.size),
        "install_type": install.name(),
        "automatic": install.silent(),
    }))
}

fn set(store: &Store, change: impl FnOnce(&mut UpdateStatus)) {
    change(&mut lock(&store.update));
}

fn phase(store: &Store, name: &str, message: &str) {
    set(store, |s| {
        s.phase = name.into();
        s.message = message.into();
        s.cancellable = name == "downloading";
    });
}

fn cancelled(store: &Store) -> Result<(), String> {
    if store.cancel_update.load(Ordering::Relaxed) { Err("Cancelled.".into()) } else { Ok(()) }
}

/// Downloads into `folder` and returns the file only when it is complete and genuine.
fn download(store: &Store, asset: &Asset, folder: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("Cannot write to {}: {e}", folder.display()))?;
    let target = folder.join(&asset.name);
    let part = folder.join(format!("{}.part", asset.name));
    let result = (|| {
        phase(store, "downloading", "Downloading the update…");
        set(store, |s| (s.done, s.total, s.percent) = (0, asset.size, 0));
        let response = ureq::get(&asset.url).set("User-Agent", "DropAir").timeout(Duration::from_secs(30 * 60)).call().map_err(explain)?;
        let mut reader = response.into_reader();
        let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; 256 * 1024];
        let mut done = 0u64;
        loop {
            cancelled(store)?;
            let read = reader.read(&mut buffer).map_err(|_| "The download was interrupted. Try again.".to_string())?;
            if read == 0 {
                break;
            }
            file.write_all(&buffer[..read]).map_err(|e| format!("Could not save the download: {e}"))?;
            hasher.update(&buffer[..read]);
            done += read as u64;
            set(store, |s| (s.done, s.percent) = (done, (done * 100 / asset.size).min(100) as u8));
        }
        if done != asset.size {
            return Err("The download was interrupted. Try again.".to_string());
        }
        phase(store, "verifying", "Checking the download…");
        let digest: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if digest != asset.digest {
            return Err("The download does not match its checksum. It was thrown away.".to_string());
        }
        drop(file);
        std::fs::rename(&part, &target).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result.map(|_| target)
}

fn temp_folder() -> PathBuf {
    std::env::temp_dir().join("drop-air-update")
}

fn downloads_folder() -> PathBuf {
    std::env::var_os("DROP_AIR_DOWNLOAD_DIR").map(PathBuf::from).or_else(dirs::download_dir).unwrap_or_else(temp_folder)
}

/// How an installation attempt ended.
enum Outcome {
    /// The new version is in place; restarting uses it.
    Installed,
    /// The Windows installer is running and Drop Air must close for it.
    Installer,
    /// Downloaded and checked, but the person has to install it.
    Manual(String),
}

/// Moves `fresh` over `program`, keeping the old copy until the move worked.
fn replace_program(fresh: &Path, program: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        // Windows cannot overwrite a running program, but it can rename it.
        let old = program.with_extension("exe.old");
        let _ = std::fs::remove_file(&old);
        std::fs::rename(program, &old).map_err(|e| e.to_string())?;
        if let Err(error) = std::fs::rename(fresh, program) {
            let _ = std::fs::rename(&old, program);
            return Err(error.to_string());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(fresh, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        // Renaming over a running program is safe on Linux: the old copy keeps running.
        std::fs::rename(fresh, program).map_err(|e| e.to_string())
    }
}

/// Removes the previous program a Windows portable update left behind.
pub fn remove_old_program() {
    if cfg!(windows) {
        if let Ok(program) = program_path() {
            let _ = std::fs::remove_file(program.with_extension("exe.old"));
        }
    }
}

fn extract_zip(archive: &Path, to: &Path) -> Result<(), String> {
    let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut entry = zip.by_name("DropAir.exe").map_err(|_| "The archive has no DropAir program.".to_string())?;
    let mut out = std::fs::File::create(to).map_err(|e| e.to_string())?;
    std::io::copy(&mut entry, &mut out).map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn extract_tar(archive: &Path, to: &Path) -> Result<(), String> {
    let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
    for entry in tar.entries().map_err(|e| e.to_string())? {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path().map_err(|e| e.to_string())?.into_owned();
        if entry.header().entry_type().is_file() && path.file_name().is_some_and(|n| n == "DropAir") {
            let mut out = std::fs::File::create(to).map_err(|e| e.to_string())?;
            return std::io::copy(&mut entry, &mut out).map(|_| ()).map_err(|e| e.to_string());
        }
    }
    Err("The archive has no DropAir program.".into())
}
#[cfg(windows)]
fn extract_tar(_: &Path, _: &Path) -> Result<(), String> {
    Err("Not a Linux installation.".into())
}

/// Replace the program inside a portable folder.
fn install_portable(store: &Store, release: &Release, zip: bool) -> Result<Outcome, String> {
    let program = program_path()?;
    let fresh = program.with_file_name(".DropAir.new");
    let archive = download(store, &release.asset, &temp_folder())?;
    phase(store, "installing", "Installing…");
    let result = if zip { extract_zip(&archive, &fresh) } else { extract_tar(&archive, &fresh) }
        .and_then(|_| replace_program(&fresh, &program));
    let _ = std::fs::remove_file(&fresh);
    let _ = std::fs::remove_file(&archive);
    result.map(|_| Outcome::Installed)
}

fn which(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
}

fn manual(store: &Store, release: &Release, command: &str) -> Result<Outcome, String> {
    let file = download(store, &release.asset, &downloads_folder())?;
    Ok(Outcome::Manual(format!(
        "Downloaded and checked, but not installed yet. Run: {command} \"{}\"",
        file.display()
    )))
}

fn install_deb(store: &Store, release: &Release) -> Result<Outcome, String> {
    if !which("pkexec") || !which("apt-get") {
        return manual(store, release, "sudo apt install");
    }
    let package = download(store, &release.asset, &temp_folder())?;
    phase(store, "installing", "Waiting for your permission to install…");
    let status = std::process::Command::new("pkexec").args(["apt-get", "install", "-y"]).arg(&package).status().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&package);
    if !status.success() {
        return Err("The installation was cancelled or failed. Drop Air was not changed.".into());
    }
    Ok(Outcome::Installed)
}

/// Asks the Flatpak portal to update this app from the repository it was installed from.
#[cfg(target_os = "linux")]
mod portal {
    use glib::variant::{ToVariant, Variant};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;
    use std::time::Duration;

    const NAME: &str = "org.freedesktop.portal.Flatpak";
    const PATH: &str = "/org/freedesktop/portal/Flatpak";
    const MONITOR: &str = "org.freedesktop.portal.Flatpak.UpdateMonitor";

    /// `Ok(true)` = updated, `Ok(false)` = the repository has nothing newer (or there is none).
    pub fn update(progress: impl Fn(u8) + 'static) -> Result<bool, String> {
        let context = glib::MainContext::new();
        context
            .with_thread_default(|| run(&context, progress))
            .map_err(|e| e.to_string())?
    }

    fn run(context: &glib::MainContext, progress: impl Fn(u8) + 'static) -> Result<bool, String> {
        let text = |e: glib::Error| format!("Flatpak could not install the update: {}", e.message());
        let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).map_err(text)?;
        let sender = bus.unique_name().ok_or("no D-Bus name")?.trim_start_matches(':').replace('.', "_");
        let token = format!("dropair{}", std::process::id());
        let monitor = format!("{PATH}/update_monitor/{sender}/{token}");
        let main_loop = glib::MainLoop::new(Some(context), false);
        let result: Rc<RefCell<Option<Result<bool, String>>>> = Rc::default();

        let (done, quit) = (result.clone(), main_loop.clone());
        let _subscription = bus.subscribe_to_signal(
            Some(NAME), Some(MONITOR), Some("Progress"), Some(&monitor), None, gio::DBusSignalFlags::NONE,
            move |signal| {
                let info = glib::VariantDict::new(Some(&signal.parameters.child_value(0)));
                let number = |key: &str| info.lookup::<u32>(key).ok().flatten();
                let outcome = match number("status") {
                    Some(1) => Ok(false),
                    Some(2) => Ok(true),
                    Some(3) => Err(format!(
                        "Flatpak could not install the update: {}",
                        info.lookup::<String>("error_message").ok().flatten().unwrap_or_else(|| "unknown error".into())
                    )),
                    _ => return progress(number("progress").unwrap_or(0).min(100) as u8),
                };
                *done.borrow_mut() = Some(outcome);
                quit.quit();
            },
        );

        let call = |path: &str, interface: &str, method: &str, parameters: Variant| {
            bus.call_sync(Some(NAME), path, interface, method, Some(&parameters), None, gio::DBusCallFlags::NONE, 30_000, gio::Cancellable::NONE)
                .map_err(text)
        };
        let mut options: HashMap<String, Variant> = HashMap::new();
        options.insert("handle_token".into(), token.to_variant());
        call(PATH, NAME, "CreateUpdateMonitor", (options,).to_variant())?;
        call(&monitor, MONITOR, "Update", ("", HashMap::<String, Variant>::new()).to_variant())?;

        // Give up after a while; a loop that ends without a result is reported as unfinished.
        let quit = main_loop.clone();
        let timeout = glib::timeout_source_new(Duration::from_secs(15 * 60), None, glib::Priority::DEFAULT, move || {
            quit.quit();
            glib::ControlFlow::Break
        });
        timeout.attach(Some(context));
        if result.borrow().is_none() {
            main_loop.run();
        }
        timeout.destroy();
        let _ = call(&monitor, MONITOR, "Close", ().to_variant());
        let outcome = result.borrow_mut().take();
        outcome.unwrap_or_else(|| Err("Flatpak did not finish the update.".into()))
    }
}

#[cfg(target_os = "linux")]
fn install_flatpak(store: &Arc<Store>, release: &Release) -> Result<Outcome, String> {
    phase(store, "installing", "Updating through Flatpak…");
    set(store, |s| (s.done, s.total, s.percent) = (0, 0, 0));
    let progress = store.clone();
    if portal::update(move |percent| set(&progress, |s| s.percent = percent))? {
        return Ok(Outcome::Installed);
    }
    // No repository behind this install (a downloaded bundle), or it is not published there yet.
    manual(store, release, "flatpak install --user").map(|outcome| match outcome {
        Outcome::Manual(message) => Outcome::Manual(format!(
            "Flatpak found no newer version in this app's repository. {message}"
        )),
        other => other,
    })
}
#[cfg(not(target_os = "linux"))]
fn install_flatpak(_: &Arc<Store>, release: &Release) -> Result<Outcome, String> {
    Err(format!("Flatpak updates only work on Linux ({}).", release.version))
}

#[cfg(windows)]
fn run_installer(installer: &Path) -> Result<(), String> {
    crate::shell_open(installer)
}
#[cfg(not(windows))]
fn run_installer(_: &Path) -> Result<(), String> {
    Err("The Windows installer only runs on Windows.".into())
}

fn install(store: &Arc<Store>) -> Result<(Outcome, String), String> {
    phase(store, "checking", "Checking…");
    let release = check(store, false)?.ok_or("No update available.")?;
    let outcome = match install_type() {
        Install::WindowsSetup => {
            let installer = download(store, &release.asset, &temp_folder())?;
            phase(store, "installing", "Starting the installer…");
            run_installer(&installer).map(|_| Outcome::Installer)
        }
        Install::WindowsPortable => install_portable(store, &release, true),
        Install::LinuxPortable => install_portable(store, &release, false),
        Install::LinuxDeb => install_deb(store, &release),
        Install::Flatpak => install_flatpak(store, &release),
        Install::Unsupported => Err("This copy cannot update itself. Get the new version from the release page.".into()),
    }?;
    Ok((outcome, release.version))
}

/// Downloads and installs in the background. A second call while one runs does nothing.
pub fn start(store: Arc<Store>, ui: Ui) {
    {
        let mut status = lock(&store.update);
        if status.running || status.phase == "ready" {
            return;
        }
        *status = UpdateStatus { running: true, phase: "checking".into(), message: "Checking…".into(), ..Default::default() };
        store.cancel_update.store(false, Ordering::Relaxed);
    }
    std::thread::spawn(move || {
        let result = install(&store);
        let quit = matches!(result, Ok((Outcome::Installer, _)));
        set(&store, |status| {
            status.running = false;
            status.cancellable = false;
            match result {
                Ok((Outcome::Installed, version)) => {
                    status.phase = "ready".into();
                    status.percent = 100;
                    status.message = format!("Version {version} is installed. Restart Drop Air to use it.");
                }
                Ok((Outcome::Installer, _)) => {
                    status.phase = "installer".into();
                    status.message = "The installer is open. Drop Air closes so it can finish.".into();
                }
                Ok((Outcome::Manual(message), _)) => {
                    status.phase = "manual".into();
                    status.message = message;
                }
                Err(error) => {
                    let stopped = store.cancel_update.load(Ordering::Relaxed);
                    status.phase = if stopped { "cancelled" } else { "error" }.into();
                    status.message = if stopped { "Update cancelled.".into() } else { format!("Update failed: {error}") };
                    status.error = if stopped { String::new() } else { error };
                }
            }
        });
        if quit {
            ui.quit_soon();
        }
    });
}

pub fn cancel(store: &Store) {
    if lock(&store.update).cancellable {
        store.cancel_update.store(true, Ordering::Relaxed);
    }
}

/// Starts the installed new version and quits this one. Only after a successful install.
pub fn restart(store: &Store, ui: &Ui) -> Result<(), String> {
    if lock(&store.update).phase != "ready" {
        return Err("There is no installed update to restart into.".into());
    }
    let keep: Vec<String> = std::env::args().skip(1).filter(|a| a != "--after-restart").collect();
    let mut command = if install_type() == Install::Flatpak {
        // A new sandbox of the updated app; this one still runs the old files.
        let mut command = std::process::Command::new("flatpak-spawn");
        command.args(["--latest-version", "/app/bin/DropAir"]);
        command
    } else {
        // The path the program was started from now holds the new version.
        let program = std::env::current_exe().map_err(|e| e.to_string())?;
        let text = program.to_string_lossy().trim_end_matches(" (deleted)").trim_end_matches(".exe.old").to_string();
        let text = if cfg!(windows) && !text.ends_with(".exe") { format!("{text}.exe") } else { text };
        std::process::Command::new(text)
    };
    command
        .arg("--after-restart")
        .args(keep)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("Drop Air could not restart itself: {e}. Close and open it again."))?;
    ui.quit_soon();
    Ok(())
}

/// Looks for updates shortly after the start and then every few hours.
pub fn background(store: Arc<Store>, ui: Ui) {
    // Test runs and scripts must not call GitHub.
    if std::env::var_os("DROP_AIR_NO_UPDATE_CHECK").is_some() {
        return;
    }
    let first = if test_url().is_some() { 1 } else { 20 };
    let _ = std::thread::Builder::new().name("updates".into()).stack_size(512 * 1024).spawn(move || {
        std::thread::sleep(Duration::from_secs(first));
        loop {
            let settings = store.settings();
            if settings.auto_update_check {
                if let Ok(Some(_)) = check(&store, false) {
                    if settings.auto_update_install && install_type().silent() {
                        start(store.clone(), ui.clone());
                    }
                }
            }
            std::thread::sleep(CHECK_EVERY);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Install; 5] =
        [Install::WindowsSetup, Install::WindowsPortable, Install::LinuxPortable, Install::LinuxDeb, Install::Flatpak];

    fn release(version: &str) -> Value {
        let assets: Vec<Value> = ALL
            .iter()
            .map(|install| {
                let name = install.asset_name(version, "x86_64").unwrap();
                json!({ "name": name, "size": 5, "state": "uploaded", "digest": format!("sha256:{}", "a".repeat(64)),
                    "browser_download_url": format!("{TRUSTED}releases/download/{version}/{name}") })
            })
            .collect();
        json!({ "tag_name": version, "body": "notes", "assets": assets })
    }

    #[test]
    fn each_installation_gets_its_own_file() {
        let releases = json!([release("2.1.0")]);
        for install in ALL {
            let found = newest(&releases, "2.0.0", install, "x86_64").unwrap();
            assert_eq!(Some(found.asset.name), install.asset_name("2.1.0", "x86_64"));
        }
        assert!(newest(&releases, "2.0.0", Install::Unsupported, "x86_64").is_none());
        for install in ALL {
            assert!(newest(&releases, "2.0.0", install, "aarch64").is_none());
        }
    }

    #[test]
    fn only_newer_published_rust_releases_count() {
        let mut beta = release("2.9.0");
        beta["prerelease"] = json!(true);
        let mut draft = release("2.8.0");
        draft["draft"] = json!(true);
        let releases = json!([release("1.9.0"), release("2.1.0"), release("2.0.5"), beta, draft]);
        let found = |current| newest(&releases, current, Install::Flatpak, "x86_64").map(|r| r.version);
        assert_eq!(found("2.0.0").as_deref(), Some("2.1.0"));
        assert_eq!(found("1.0.0").as_deref(), Some("2.1.0"));
        assert_eq!(found("2.1.0"), None);
        assert_eq!(found("2.2.0"), None);
    }

    #[test]
    fn incomplete_releases_are_not_offered() {
        let broken = |change: &dyn Fn(&mut Value)| {
            let mut value = release("2.1.0");
            for asset in value["assets"].as_array_mut().unwrap() {
                change(asset);
            }
            newest(&json!([value]), "2.0.0", Install::LinuxDeb, "x86_64")
        };
        assert!(broken(&|a| a["size"] = json!(0)).is_none());
        assert!(broken(&|a| a["digest"] = Value::Null).is_none());
        assert!(broken(&|a| a["state"] = json!("starter")).is_none());
        assert!(broken(&|a| a["name"] = json!("something-else.bin")).is_none());
        assert!(broken(&|a| a["browser_download_url"] = json!("https://example.com/x")).is_none());
        assert!(broken(&|_| {}).is_some());
    }

    #[test]
    fn installations_are_recognised() {
        let path = |p: &str| PathBuf::from(p);
        assert_eq!(classify(true, false, false, &path("C:/x/DropAir.exe"), false), Install::WindowsSetup);
        assert_eq!(classify(true, true, false, &path("C:/x/DropAir.exe"), false), Install::WindowsPortable);
        // Flatpak wins over every path: its program folder is read-only.
        assert_eq!(classify(false, false, true, &path("/app/bin/DropAir"), false), Install::Flatpak);
        assert_eq!(classify(false, false, false, &path("/usr/bin/DropAir"), true), Install::LinuxDeb);
        assert_eq!(classify(false, false, false, &path("/usr/local/bin/DropAir"), true), Install::LinuxPortable);
        assert_eq!(classify(false, false, false, &path("/home/a/.local/bin/DropAir"), true), Install::LinuxPortable);
        assert_eq!(classify(false, false, false, &path("/opt/x/DropAir"), false), Install::Unsupported);
    }
}
