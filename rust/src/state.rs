//! Settings, shared files, text items, session keys and pairing requests.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const STAGING_PREFIX: &str = ".dropair-";
const CLIENT_TTL: u64 = 30;
const PAIR_TTL: u64 = 120;
const MAX_TEXT_ITEMS: usize = 40;
const MAX_TEXT_CHARS: usize = 20_000;

/// A poisoned lock still holds usable data; never take the whole server down for it.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn random_hex(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    getrandom::getrandom(&mut buffer).expect("the system random source failed");
    buffer.iter().map(|b| format!("{b:02x}")).collect()
}

fn env_number(name: &str, fallback: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(fallback)
}

/// The link key changes every 5 minutes; the old one keeps working 2 more.
fn session_ttl() -> u64 {
    env_number("DROP_AIR_SESSION_TTL_SECONDS", 300)
}

fn session_grace() -> u64 {
    env_number("DROP_AIR_SESSION_GRACE_SECONDS", 120)
}

/// A "to" value: one page id or several separated by commas.
pub fn clean_ids(value: &str) -> String {
    let ids: Vec<String> = value
        .split(',')
        .map(|id| id.chars().filter(char::is_ascii_alphanumeric).take(64).collect::<String>())
        .filter(|id| !id.is_empty())
        .take(16)
        .collect();
    ids.join(",")
}

/// Is any of the recipients one of these ids?
pub fn addressed_to(to: &str, ids: &HashSet<String>) -> bool {
    to.split(',').any(|id| ids.contains(id))
}

pub fn clean_device_name(value: &str) -> String {
    let name: String = value.chars().filter(|c| !c.is_control()).collect();
    let name: String = name.trim().chars().take(32).collect();
    if name.is_empty() { "Drop Air device".into() } else { name }
}

/// Home networks, and the 169.254 addresses two PCs give themselves on a direct cable.
fn pairable(address: IpAddr) -> bool {
    matches!(address, IpAddr::V4(v4) if v4.is_private() || v4.is_link_local())
}

/// Turn an uploaded name into a plain Windows-safe file name, keeping Unicode.
pub fn safe_file_name(raw: &str) -> String {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = last
        .chars()
        .map(|c| if c.is_control() || "<>:\"|?*".contains(c) { '_' } else { c })
        .collect();
    let trimmed = cleaned.trim_start_matches(['.', ' ']).trim_end_matches(['.', ' ']);
    let mut name: String = trimmed.chars().take(180).collect();
    // Linux limits a name to 255 bytes; leave room for " (1)" and temporary endings.
    while name.len() > 230 {
        name.pop();
    }
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()));
    if reserved {
        name.insert(0, '_');
    }
    if name.is_empty() { format!("file_{}", now()) } else { name }
}

/// A file name or a relative path from a dropped folder (`Photos/trip/a.jpg`). Every part is
/// cleaned like a file name; `..`, empty parts and absolute paths cannot get out of the folder.
pub fn safe_rel_path(raw: &str) -> String {
    let parts: Vec<String> = raw.split(['/', '\\']).filter(|p| !p.is_empty() && *p != "." && *p != "..").take(12).map(safe_file_name).collect();
    if parts.is_empty() { safe_file_name("") } else { parts.join("/") }
}

/// `report.pdf`, then `report_1.pdf`, `report_2.pdf`, ... (only the file part of a path is numbered)
pub fn numbered_name(name: &str, index: u32) -> String {
    if index == 0 {
        return name.to_string();
    }
    let (dir, file) = match name.rfind('/') {
        Some(slash) => (&name[..=slash], &name[slash + 1..]),
        None => ("", name),
    };
    match file.rfind('.') {
        Some(dot) if dot > 0 => format!("{dir}{}_{index}{}", &file[..dot], &file[dot..]),
        _ => format!("{dir}{file}_{index}"),
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub access_code: String,
    pub auto_cleanup_minutes: u64,
    pub auto_cleanup_days: u64,
    pub auto_cleanup_max_files: u64,
    pub max_upload_gb: f64,
    pub launch_browser_on_start: bool,
    pub device_name: String,
    pub discoverable: bool,
    pub network_mode: String,
    /// minutes hidden in the tray before sharing turns off; 0 = never
    pub tray_sleep_minutes: u64,
    /// look for new versions on GitHub
    pub auto_update_check: bool,
    /// install them without asking, where that needs no password or installer
    pub auto_update_install: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            access_code: std::env::var("DROP_AIR_CODE").unwrap_or_default().trim().to_string(),
            auto_cleanup_minutes: env_number("DROP_AIR_AUTO_CLEANUP_MINUTES", 10),
            auto_cleanup_days: env_number("DROP_AIR_AUTO_CLEANUP_DAYS", 0),
            auto_cleanup_max_files: env_number("DROP_AIR_AUTO_CLEANUP_MAX_FILES", 0),
            max_upload_gb: std::env::var("DROP_AIR_MAX_UPLOAD_GB").ok().and_then(|v| v.parse().ok()).unwrap_or(10.0),
            launch_browser_on_start: true,
            device_name: "Drop Air device".into(),
            discoverable: false,
            network_mode: "auto".into(),
            tray_sleep_minutes: 10,
            auto_update_check: true,
            auto_update_install: false,
        }
    }
}

impl Settings {
    pub fn limit_bytes(&self) -> u64 {
        (self.max_upload_gb * 1024.0 * 1024.0 * 1024.0) as u64
    }

    pub fn limit_label(&self) -> String {
        if self.max_upload_gb >= 1.0 {
            format!("{} GB", self.max_upload_gb)
        } else {
            format!("{} MB", (self.max_upload_gb * 1024.0).round())
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct TextItem {
    #[serde(deserialize_with = "id_as_string")]
    pub id: String,
    pub text: String,
    pub created: u64,
    /// recipient and sender page ids of a private send; empty = everyone
    #[serde(default)]
    pub to: String,
    #[serde(default)]
    pub from: String,
    /// the sender's device name when it was sent
    #[serde(default)]
    pub from_name: String,
}

/// Who sent a file and who may see it. An empty `to` means everyone.
#[derive(Clone, Default)]
pub struct Route {
    pub to: String,
    pub from: String,
    pub from_name: String,
}

/// A PC that was allowed with "Always allow"; each approval has its own secret.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Trusted {
    pub name: String,
    pub tokens: Vec<String>,
}

// Older Python versions wrote numeric ids.
fn id_as_string<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(s) => s,
        other => other.to_string(),
    })
}

#[derive(Clone, Serialize)]
pub struct FileEntry {
    pub name: String,
    pub size: u64,
    pub modified: u64,
    pub to: String,
    #[serde(skip)]
    pub from: String,
    pub from_name: String,
}

struct SessionState {
    key: String,
    expires_at: u64,
    previous: HashMap<String, u64>,
}

pub struct Client {
    pub name: String,
    pub seen: u64,
    pub since: u64,
    pub ip: IpAddr,
    /// self-reported by the page: operating system, browser, screen size
    pub os: String,
    pub browser: String,
    pub screen: String,
}

#[derive(Clone, Serialize)]
pub struct PairRequest {
    pub id: String,
    pub device_id: String,
    pub device_name: String,
    pub address: String,
    pub created_at: u64,
    pub expires_at: u64,
    pub decision: &'static str,
    /// handed to the requester once, after "Always allow"
    #[serde(skip)]
    pub trust_token: String,
}

#[derive(Clone, Serialize)]
pub struct Peer {
    pub device_id: String,
    pub device_name: String,
    pub address: String,
    pub port: u16,
    pub transports: Vec<&'static str>,
    #[serde(skip)]
    pub fullname: String,
    #[serde(skip)]
    pub discovery_generation: u64,
}

#[derive(Clone, Serialize, Default)]
pub struct UpdateStatus {
    pub running: bool,
    /// checking, downloading, verifying, installing, ready, installer, manual, cancelled, error
    pub phase: String,
    /// bytes downloaded and expected
    pub done: u64,
    pub total: u64,
    pub cancellable: bool,
    pub percent: u8,
    pub message: String,
    pub error: String,
}

pub struct Store {
    pub data_dir: PathBuf,
    pub upload_dir: PathBuf,
    pub device_id: String,
    /// changes on every start; lets the window know whether to play the start-up animation
    pub boot_id: String,
    pub recovery_secret: Mutex<String>,
    /// devices the host removed, until Drop Air quits: address -> name
    pub blocked: Mutex<HashMap<IpAddr, String>>,
    pub settings: Mutex<Settings>,
    pub texts: Mutex<Vec<TextItem>>,
    session: Mutex<SessionState>,
    pub clients: Mutex<HashMap<String, Client>>,
    /// file name -> (recipient client id, sender client id) for private sends
    pub routes: Mutex<HashMap<String, Route>>,
    /// device id -> PC allowed without asking
    pub trusted: Mutex<HashMap<String, Trusted>>,
    pub pairs: Mutex<Vec<PairRequest>>,
    pub pair_attempts: Mutex<HashMap<String, Vec<Instant>>>,
    pub peers: Mutex<HashMap<String, Peer>>,
    pub discovery_status: Mutex<String>,
    pub rediscover: Mutex<bool>,
    /// names currently being published, hidden from listings until complete
    pub publishing: Mutex<HashSet<String>>,
    /// How many files of each folder upload have arrived so far.
    pub bundles: Mutex<HashMap<String, usize>>,
    pub update: Mutex<UpdateStatus>,
    /// newer version found by the last check
    pub update_found: Mutex<Option<String>>,
    pub cancel_update: std::sync::atomic::AtomicBool,
    pub port: std::sync::atomic::AtomicU16,
    /// sharing is off while the app has been in the tray too long
    pub asleep: std::sync::atomic::AtomicBool,
}

pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("DROP_AIR_DATA_DIR").filter(|v| !v.is_empty()) {
        return dir.into();
    }
    let app_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    if let Some(dir) = app_dir.filter(|d| d.join("portable.mode").is_file()) {
        return dir.join("data");
    }
    dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("DropAir")
}

fn read_or_create(path: &Path, valid: impl Fn(&str) -> bool, make: impl Fn() -> String) -> String {
    if let Ok(value) = std::fs::read_to_string(path) {
        let value = value.trim().to_string();
        if valid(&value) {
            return value;
        }
    }
    let value = make();
    let _ = std::fs::write(path, &value);
    value
}

fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let temporary = path.with_extension("tmp");
    std::fs::write(&temporary, data)?;
    std::fs::rename(&temporary, path)
}

impl Store {
    pub fn open(data_dir: PathBuf) -> std::io::Result<Store> {
        let upload_dir = data_dir.join("uploads");
        std::fs::create_dir_all(&upload_dir)?;
        let device_id = read_or_create(&data_dir.join("device-id"), |v| v.len() == 32 && v.bytes().all(|b| b.is_ascii_hexdigit()), || random_hex(16));
        // A new key and cookie secret every start: links from before a restart stop working.
        let recovery_secret = random_hex(32);
        let mut settings: Settings = std::fs::read(data_dir.join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        settings.device_name = clean_device_name(&settings.device_name);
        let texts = std::fs::read(data_dir.join("text_items.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let session = SessionState { key: random_hex(16), expires_at: now() + session_ttl(), previous: HashMap::new() };
        let trusted: HashMap<String, Trusted> = std::fs::read(data_dir.join("trusted.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let store = Store {
            data_dir,
            upload_dir,
            device_id,
            boot_id: random_hex(6),
            recovery_secret: Mutex::new(recovery_secret),
            blocked: Default::default(),
            settings: Mutex::new(settings),
            texts: Mutex::new(texts),
            session: Mutex::new(session),
            clients: Default::default(),
            routes: Default::default(),
            trusted: Mutex::new(trusted),
            pairs: Default::default(),
            pair_attempts: Default::default(),
            peers: Default::default(),
            discovery_status: Mutex::new("Searching local Wi-Fi".into()),
            rediscover: Mutex::new(false),
            publishing: Default::default(),
            bundles: Default::default(),
            update: Default::default(),
            update_found: Default::default(),
            cancel_update: Default::default(),
            port: Default::default(),
            asleep: Default::default(),
        };
        Ok(store)
    }

    pub fn port(&self) -> u16 {
        self.port.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    pub fn save_settings(&self, settings: Settings) -> std::io::Result<()> {
        let data = serde_json::to_vec_pretty(&settings)?;
        write_atomic(&self.data_dir.join("settings.json"), &data)?;
        *lock(&self.settings) = settings;
        Ok(())
    }

    /// Current key and seconds left, rotating it when it has expired.
    pub fn session(&self) -> (String, u64) {
        let mut session = lock(&self.session);
        let time = now();
        session.previous.retain(|_, expires| *expires > time);
        if time >= session.expires_at {
            let old = std::mem::replace(&mut session.key, random_hex(16));
            let expired_at = session.expires_at;
            session.previous.insert(old, expired_at + session_grace());
            session.previous.retain(|_, expires| *expires > time);
            session.expires_at = time + session_ttl();
        }
        (session.key.clone(), session.expires_at.saturating_sub(time))
    }

    /// Remove a device: block its address and replace the secrets it has seen.
    /// Other devices pick up the new key on their next refresh.
    pub fn kick(&self, client_id: &str) -> bool {
        let Some(client) = lock(&self.clients).remove(client_id) else { return false };
        lock(&self.blocked).insert(client.ip, client.name);
        lock(&self.clients).retain(|_, c| c.ip != client.ip);
        let secret = random_hex(32);
        *lock(&self.recovery_secret) = secret;
        let mut session = lock(&self.session);
        let old = std::mem::replace(&mut session.key, random_hex(16));
        session.previous.insert(old, now() + session_grace());
        session.expires_at = now() + session_ttl();
        true
    }

    pub fn is_asleep(&self) -> bool {
        self.asleep.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Turn sharing off. Every link handed out so far stops working.
    pub fn sleep(&self) {
        self.asleep.store(true, std::sync::atomic::Ordering::Relaxed);
        let mut session = lock(&self.session);
        session.key = random_hex(16);
        session.previous.clear();
        session.expires_at = now() + session_ttl();
        lock(&self.clients).clear();
    }

    /// Sharing is back at once, with a QR code that has its full time left.
    pub fn wake(&self) {
        if self.asleep.swap(false, std::sync::atomic::Ordering::Relaxed) {
            let mut session = lock(&self.session);
            session.expires_at = now() + session_ttl();
        }
    }

    pub fn is_valid_key(&self, supplied: &str) -> bool {
        let (current, _) = self.session();
        supplied == current || lock(&self.session).previous.get(supplied).is_some_and(|e| *e > now())
    }

    pub fn public_url(&self) -> String {
        let mode = crate::network::effective_mode(&self.settings().network_mode);
        let address = if mode == "auto" { crate::network::preferred_address(&crate::network::interfaces()) } else {
            crate::network::interfaces().into_iter().find(|interface| match mode.as_str() {
                "ethernet" => interface.kind == crate::network::InterfaceKind::Ethernet,
                "wifi" => interface.kind == crate::network::InterfaceKind::Wifi,
                _ => false,
            }).map(|interface| interface.address)
        };
        let Some(address) = address else { return String::new(); };
        let mut url = format!("http://{}:{}/?k={}", address, self.port(), self.session().0);
        let code = self.settings().access_code;
        if !code.is_empty() {
            url.push_str("&code=");
            url.push_str(&encode(&code));
        }
        url + "&view=transfers"
    }

    pub fn local_url(&self) -> String {
        format!("http://127.0.0.1:{}/?desktop=1", self.port())
    }

    pub fn files(&self) -> Vec<FileEntry> {
        let publishing = lock(&self.publishing).clone();
        let routes = lock(&self.routes).clone();
        let mut found: Vec<(SystemTime, FileEntry)> = Vec::new();
        let mut folders = vec![(self.upload_dir.clone(), String::new())];
        while let Some((folder, prefix)) = folders.pop() {
            let Ok(entries) = std::fs::read_dir(&folder) else { continue };
            for entry in entries.flatten() {
                let Ok(leaf) = entry.file_name().into_string() else { continue };
                if leaf.starts_with(STAGING_PREFIX) {
                    continue;
                }
                let name = format!("{prefix}{leaf}");
                let Ok(meta) = entry.metadata() else { continue };
                if meta.is_dir() {
                    if !std::fs::symlink_metadata(entry.path()).is_ok_and(|m| m.file_type().is_symlink()) {
                        folders.push((entry.path(), format!("{name}/")));
                    }
                    continue;
                }
                if !meta.is_file() || publishing.contains(&name) {
                    continue;
                }
                let Ok(modified) = meta.modified() else { continue };
                let Ok(seconds) = modified.duration_since(UNIX_EPOCH).map(|d| d.as_secs()) else { continue };
                let Route { to, from, from_name } = routes.get(&name).cloned().unwrap_or_default();
                found.push((modified, FileEntry { name, size: meta.len(), modified: seconds, to, from, from_name }));
            }
        }
        found.sort_by(|a, b| b.0.cmp(&a.0));
        found.into_iter().map(|(_, f)| f).collect()
    }

    /// Path of an existing shared file; every part of the name must be a plain file name.
    pub fn file_path(&self, name: &str) -> Option<PathBuf> {
        if name.is_empty() || name.split('/').any(|p| p.is_empty() || p == "." || p == ".." || p.contains(['\\', ':']) || p.starts_with(STAGING_PREFIX)) {
            return None;
        }
        let path = self.upload_dir.join(name);
        std::fs::symlink_metadata(&path).ok().filter(|m| m.is_file())?;
        Some(path)
    }

    pub fn delete_file(&self, name: &str) -> bool {
        let Some(path) = self.file_path(name) else { return false };
        let removed = std::fs::remove_file(&path).is_ok();
        if removed {
            lock(&self.routes).remove(name);
            // a dropped folder disappears with its last file
            let mut folder = path.parent().map(Path::to_path_buf);
            while let Some(dir) = folder.filter(|d| *d != self.upload_dir && d.starts_with(&self.upload_dir)) {
                if std::fs::remove_dir(&dir).is_err() {
                    break;
                }
                folder = dir.parent().map(Path::to_path_buf);
            }
        }
        removed
    }

    /// Half-received folder uploads that nobody finished are removed after an hour.
    fn remove_stale_bundles(&self) {
        let Ok(entries) = std::fs::read_dir(&self.upload_dir) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let old = entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age.as_secs() > 3600);
            if old && name.starts_with(&format!("{STAGING_PREFIX}bundle-")) && entry.path().is_dir() {
                let id = name.trim_start_matches(&format!("{STAGING_PREFIX}bundle-")).to_string();
                lock(&self.bundles).remove(&id);
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }

    pub fn clear_uploads(&self) -> usize {
        let count = self.files().len();
        lock(&self.routes).clear();
        lock(&self.bundles).clear();
        if let Ok(entries) = std::fs::read_dir(&self.upload_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let _ = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
            }
        }
        count
    }

    fn save_texts(&self, texts: &[TextItem]) {
        if let Ok(data) = serde_json::to_vec(texts) {
            let _ = write_atomic(&self.data_dir.join("text_items.json"), &data);
        }
    }

    pub fn add_text(&self, text: &str, to: String, from: String, from_name: String) -> Option<TextItem> {
        let text: String = text.chars().take(MAX_TEXT_CHARS).collect();
        if text.trim().is_empty() {
            return None;
        }
        let item = TextItem { id: random_hex(8), text, created: now(), to, from, from_name };
        let mut texts = lock(&self.texts);
        texts.insert(0, item.clone());
        texts.truncate(MAX_TEXT_ITEMS);
        self.save_texts(&texts);
        Some(item)
    }

    pub fn retain_texts(&self, keep: impl Fn(&TextItem) -> bool) -> bool {
        let mut texts = lock(&self.texts);
        let before = texts.len();
        texts.retain(|t| keep(t));
        let changed = texts.len() != before;
        if changed {
            self.save_texts(&texts);
        }
        changed
    }

    pub fn cleanup(&self) {
        let settings = self.settings();
        let time = now();
        let ages = [settings.auto_cleanup_minutes * 60, settings.auto_cleanup_days * 86_400];
        let max_age = ages.into_iter().filter(|a| *a > 0).min();
        let mut kept = 0;
        for file in self.files() {
            let expired = max_age.is_some_and(|age| time.saturating_sub(file.modified) > age);
            let overflow = settings.auto_cleanup_max_files > 0 && kept >= settings.auto_cleanup_max_files;
            if expired || overflow {
                self.delete_file(&file.name);
            } else {
                kept += 1;
            }
        }
        self.remove_stale_bundles();
        let ttl = text_ttl_minutes() * 60;
        if ttl > 0 {
            self.retain_texts(|t| t.created + ttl >= time);
        }
        lock(&self.clients).retain(|_, c| c.seen + CLIENT_TTL >= time);
    }

    /// Every page id that belongs to the same device as `client_id`.
    pub fn same_device(&self, client_id: &str) -> HashSet<String> {
        let clients = lock(&self.clients);
        let mut ids = HashSet::from([client_id.to_string()]);
        if let Some(me) = clients.get(client_id) {
            ids.extend(clients.iter().filter(|(_, c)| c.ip == me.ip && c.name == me.name).map(|(id, _)| id.clone()));
        }
        ids
    }

    /// One entry per device: pages with the same name and address (a second
    /// browser or private tab) are merged. Addresses and details are only for the host.
    pub fn clients_json(&self, details: bool) -> Vec<Value> {
        let time = now();
        let clients = lock(&self.clients);
        let mut devices: BTreeMap<(IpAddr, &str), Vec<(&String, &Client)>> = BTreeMap::new();
        for (id, client) in clients.iter().filter(|(_, c)| c.seen + CLIENT_TTL >= time) {
            devices.entry((client.ip, client.name.as_str())).or_default().push((id, client));
        }
        let mut entries: Vec<(&String, Value)> = devices
            .into_values()
            .filter_map(|pages| {
                // The newest page that told us about itself stands for the device.
                let (id, c) = *pages.iter().max_by_key(|(id, c)| (!c.os.is_empty(), c.since, *id))?;
                let ids: Vec<&String> = pages.iter().map(|(id, _)| *id).collect();
                let mut entry = json!({ "id": id, "ids": ids, "name": c.name, "os": c.os });
                if details {
                    entry["ip"] = json!(c.ip.to_string());
                    entry["browser"] = json!(c.browser);
                    entry["screen"] = json!(c.screen);
                    let since = pages.iter().map(|(_, c)| c.since).min().unwrap_or(c.since);
                    entry["connected_seconds"] = json!(time.saturating_sub(since));
                }
                Some((id, entry))
            })
            .collect();
        entries.sort_by_key(|(id, _)| *id);
        entries.into_iter().map(|(_, entry)| entry).collect()
    }

    pub fn create_pair(&self, address: IpAddr, device_id: &str, name: &str, token: &str) -> Result<PairRequest, (u16, &'static str)> {
        let valid_id = (16..=32).contains(&device_id.len()) && device_id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if !valid_id {
            return Err((400, "invalid device"));
        }
        if !pairable(address) {
            return Err((400, "invalid network address"));
        }
        let address = address.to_string();
        let mut attempts = lock(&self.pair_attempts);
        attempts.retain(|_, list| {
            list.retain(|t| t.elapsed().as_secs() < 60);
            !list.is_empty()
        });
        let mine = attempts.entry(address.clone()).or_default();
        if mine.len() >= 4 {
            return Err((429, "too many recent connection requests"));
        }
        let mut pairs = lock(&self.pairs);
        let time = now();
        pairs.retain(|p| p.expires_at > time);
        if pairs.len() >= 24 {
            return Err((429, "the host has too many pending requests"));
        }
        if pairs.iter().any(|p| p.address == address && p.device_id == device_id && p.decision == "pending") {
            return Err((429, "a request from this device is already waiting for approval"));
        }
        mine.push(Instant::now());
        let known = !token.is_empty() && lock(&self.trusted).get(device_id).is_some_and(|t| t.tokens.iter().any(|k| k == token));
        let request = PairRequest {
            id: random_hex(24),
            device_id: device_id.into(),
            device_name: clean_device_name(name),
            address,
            created_at: time,
            expires_at: time + PAIR_TTL,
            decision: if known { "accepted" } else { "pending" },
            trust_token: String::new(),
        };
        pairs.push(request.clone());
        Ok(request)
    }

    /// What the sender is called, for "message from ..." on the receiving side.
    pub fn sender_name(&self, client_id: &str, host: bool) -> String {
        if host {
            return self.settings().device_name;
        }
        lock(&self.clients).get(client_id).map(|c| c.name.clone()).unwrap_or_default()
    }

    fn save_trusted(&self, trusted: &HashMap<String, Trusted>) {
        if let Ok(data) = serde_json::to_vec(trusted) {
            let _ = write_atomic(&self.data_dir.join("trusted.json"), &data);
        }
    }

    /// Remember a PC and return the secret it can use next time.
    pub fn trust(&self, device_id: &str, name: &str) -> String {
        let token = random_hex(24);
        let mut trusted = lock(&self.trusted);
        let entry = trusted.entry(device_id.to_string()).or_default();
        entry.name = name.to_string();
        entry.tokens.push(token.clone());
        if entry.tokens.len() > 8 {
            entry.tokens.remove(0);
        }
        self.save_trusted(&trusted);
        token
    }

    pub fn untrust(&self, device_id: &str) {
        let mut trusted = lock(&self.trusted);
        trusted.remove(device_id);
        self.save_trusted(&trusted);
    }

    pub fn pending_pairs(&self) -> Vec<PairRequest> {
        let time = now();
        lock(&self.pairs).iter().filter(|p| p.expires_at > time && p.decision == "pending").cloned().collect()
    }
}

pub fn text_ttl_minutes() -> u64 {
    env_number("DROP_AIR_TEXT_TTL_MINUTES", 10)
}

pub fn encode(value: &str) -> String {
    percent_encoding::utf8_percent_encode(value, percent_encoding::NON_ALPHANUMERIC).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_direct_cable_address_may_pair() {
        assert!(pairable("169.254.200.48".parse().unwrap()));
        assert!(pairable("192.168.1.5".parse().unwrap()));
        assert!(!pairable("8.8.8.8".parse().unwrap()));
    }

    #[test]
    fn long_names_fit_linux_file_systems() {
        let name = safe_file_name(&"\u{6f22}".repeat(200));
        assert!(name.len() <= 230 && !name.is_empty());
    }

    #[test]
    fn existing_settings_keep_values_and_default_to_automatic_network() {
        let settings: Settings = serde_json::from_str(
            r#"{"device_name":"Existing device","discoverable":true,"max_upload_gb":42.0}"#,
        ).unwrap();
        assert_eq!(settings.device_name, "Existing device");
        assert!(settings.discoverable);
        assert_eq!(settings.max_upload_gb, 42.0);
        assert_eq!(settings.network_mode, "auto");
    }

    #[test]
    fn folder_paths_stay_inside_the_upload_folder() {
        assert_eq!(safe_rel_path("RomFS/sub/a.bin"), "RomFS/sub/a.bin");
        assert_eq!(safe_rel_path("../../x/./y\\z.txt"), "x/y/z.txt");
        assert_eq!(safe_rel_path("/etc/passwd"), "etc/passwd");
        assert_eq!(numbered_name("Photos/my.dir/a", 2), "Photos/my.dir/a_2");
        assert_eq!(numbered_name("Photos/a.jpg", 1), "Photos/a_1.jpg");
    }

    #[test]
    fn file_names_cannot_escape_the_upload_folder() {
        assert_eq!(safe_file_name("..\\..\\windows\\evil.exe"), "evil.exe");
        assert_eq!(safe_file_name("../.dropair-x"), "dropair-x");
        assert_eq!(safe_file_name("a:b?.txt"), "a_b_.txt");
        assert_eq!(safe_file_name("CON.txt"), "_CON.txt");
        assert_eq!(safe_file_name("Übersicht 2026.pdf"), "Übersicht 2026.pdf");
        assert!(safe_file_name("..").starts_with("file_"));
    }

    #[test]
    fn duplicate_names_get_numbers() {
        assert_eq!(numbered_name("a.tar.gz", 1), "a.tar_1.gz");
        assert_eq!(numbered_name("noext", 2), "noext_2");
    }
}
