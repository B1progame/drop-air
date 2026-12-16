//! Drop Air: local file and text sharing with a small tray app for Windows and Linux.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod desktop;
mod discovery;
mod network;
mod server;
mod state;
mod update;

use desktop::{Desktop, Page, SelfTest};
use state::Store;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use wry::WebContext;

const LOGO: &[u8] = include_bytes!("../../web/logo.png");

pub enum UserEvent {
    Show,
    Attention,
    Quit,
    Menu(String),
    /// A message from the page in our own window.
    Page(String),
}

/// Lets server threads talk to the window; does nothing when running headless.
#[derive(Clone)]
pub struct Ui(Option<EventLoopProxy<UserEvent>>);

impl Ui {
    fn send(&self, event: UserEvent) {
        if let Some(proxy) = &self.0 {
            let _ = proxy.send_event(event);
        }
    }
    pub fn show(&self) {
        self.send(UserEvent::Show);
    }
    pub fn attention(&self) {
        self.send(UserEvent::Attention);
    }
    /// Quit after the current HTTP response had time to leave.
    pub fn quit_soon(&self) {
        let ui = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            match &ui.0 {
                Some(_) => ui.send(UserEvent::Quit),
                None => std::process::exit(0),
            }
        });
    }
}

#[cfg(windows)]
pub fn shell_open(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    // ShellExecute shows the elevation prompt the installer needs.
    let result = unsafe {
        ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), wide.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL)
    };
    if result as isize > 32 { Ok(()) } else { Err("Windows could not start the installer.".into()) }
}

/// Opens a folder, file or web address with the desktop's default program.
pub fn open_with_system(target: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    let program = "explorer";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let program = "xdg-open";
    std::process::Command::new(program).arg(target).spawn().map(|_| ())
}

/// Ask an already running Drop Air (either edition) to show its window.
fn activate_running(data_dir: &Path) -> bool {
    let Ok(port) = std::fs::read_to_string(data_dir.join("port")) else { return false };
    let Ok(port) = port.trim().parse::<u16>() else { return false };
    ureq::post(&format!("http://127.0.0.1:{port}/api/admin/show"))
        .timeout(Duration::from_millis(700))
        .call()
        .is_ok()
}

/// Each PC gets its own random port and keeps it, so links survive restarts.
/// `PORT` overrides it.
fn port_candidates(data_dir: &Path) -> Vec<u16> {
    if let Some(port) = std::env::var("PORT").ok().and_then(|p| p.parse::<u16>().ok()) {
        return (port..port.saturating_add(50)).collect();
    }
    let saved = std::fs::read_to_string(data_dir.join("preferred-port")).ok().and_then(|p| p.trim().parse::<u16>().ok());
    let random = (0..50).map(|_| {
        let mut bytes = [0u8; 4];
        getrandom::getrandom(&mut bytes).expect("the system random source failed");
        20_000 + (u32::from_le_bytes(bytes) % 29_000) as u16
    });
    saved.into_iter().chain(random).collect()
}

/// A listening socket with large buffers, so one wired connection can fill a fast link
/// (the operating system may lower the sizes). Must run inside the Tokio runtime.
fn listener_on(port: u16) -> std::io::Result<tokio::net::TcpListener> {
    let socket = tokio::net::TcpSocket::new_v4()?;
    #[cfg(not(windows))]
    socket.set_reuseaddr(true)?;
    let _ = socket.set_recv_buffer_size(4 * 1024 * 1024);
    let _ = socket.set_send_buffer_size(4 * 1024 * 1024);
    socket.bind(std::net::SocketAddr::from(([0, 0, 0, 0], port)))?;
    socket.listen(1024)
}

fn serve(store: Arc<Store>, ui: Ui) -> std::io::Result<tokio::runtime::Runtime> {
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?;
    let candidates = port_candidates(&store.data_dir);
    let listener = runtime.block_on(async {
        let mut last = std::io::Error::other("no free port");
        for port in candidates {
            match listener_on(port) {
                Ok(listener) => return Ok(listener),
                Err(error) => last = error,
            }
        }
        Err(last)
    })?;
    let port = listener.local_addr()?.port();
    store.port.store(port, std::sync::atomic::Ordering::Relaxed);
    std::fs::write(store.data_dir.join("port"), port.to_string())?;
    if std::env::var_os("PORT").is_none() {
        std::fs::write(store.data_dir.join("preferred-port"), port.to_string())?;
    }
    update::background(store.clone(), ui.clone());
    let router = server::router(server::App { store: store.clone(), ui });
    runtime.spawn(async move {
        let _ = axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>()).await;
    });
    // Expire files even while no page is polling.
    runtime.spawn(async move {
        loop {
            store.cleanup();
            tokio::time::sleep(Duration::from_secs(15)).await;
        }
    });
    Ok(runtime)
}

fn shutdown(store: &Store) {
    store.clear_uploads();
    store.retain_texts(|_| false);
    let _ = std::fs::remove_file(store.data_dir.join("port"));
}

/// Old Python releases kept a ~430 MB rollback copy and a browser profile.
/// Never delete the folder we run from: some old installs lived in `rollback`.
fn remove_leftovers(data_dir: std::path::PathBuf) {
    std::thread::spawn(move || {
        update::remove_old_program();
        // Unknown program location means nothing can safely be ruled out.
        let Ok(program) = std::env::current_exe().and_then(std::fs::canonicalize) else { return };
        for name in ["rollback", "browser-profile"] {
            let Ok(folder) = std::fs::canonicalize(data_dir.join(name)) else { continue };
            if !program.starts_with(&folder) {
                let _ = std::fs::remove_dir_all(folder);
            }
        }
    });
}

/// When sharing should turn off, if the window is hidden and the setting asks for it.
fn sleep_at(store: &Store, hidden_since: Option<Instant>) -> Option<Instant> {
    let minutes = store.settings().tray_sleep_minutes;
    hidden_since.filter(|_| minutes > 0 && !store.is_asleep()).map(|since| since + Duration::from_secs(minutes * 60))
}

fn logo_rgba() -> (Vec<u8>, u32, u32) {
    let mut reader = png::Decoder::new(std::io::Cursor::new(LOGO)).read_info().expect("embedded logo");
    let mut pixels = vec![0; reader.output_buffer_size().expect("embedded logo")];
    let info = reader.next_frame(&mut pixels).expect("embedded logo");
    pixels.truncate(info.buffer_size());
    (pixels, info.width, info.height)
}

/// The tray icon library is loaded at run time and the tray crate panics when it is missing,
/// so check first: without it Drop Air simply runs without a tray icon.
#[cfg(not(windows))]
fn tray_available() -> bool {
    ["libayatana-appindicator3.so.1", "libappindicator3.so.1", "libayatana-appindicator3.so", "libappindicator3.so"]
        .iter()
        .any(|name| unsafe { libloading::Library::new(name) }.is_ok())
}
#[cfg(windows)]
fn tray_available() -> bool {
    true
}

const HELP: &str = "  (no option)     open the app window
  --headless      run the server only, no window or tray (open the printed address in any browser)
  --window        force the window even when no display was detected
  --native-frame  use the title bar of your desktop instead of Drop Air's own (Linux)
  --version       print the version

  DROP_AIR_SOFTWARE_RENDERING=1   draw without the graphics card (blank or black window)";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") {
        println!("Drop Air {}", state::VERSION);
        return;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("Drop Air {}\n\n{HELP}", state::VERSION);
        return;
    }
    // Set by the updater: give the old program a moment to quit and free its port.
    if args.iter().any(|a| a == "--after-restart") {
        std::thread::sleep(Duration::from_secs(2));
    }
    // On Linux without a display (SSH, a server) there is no window to open, so run as a server.
    let no_display = cfg!(all(unix, not(target_os = "macos")))
        && std::env::var_os("DISPLAY").is_none()
        && std::env::var_os("WAYLAND_DISPLAY").is_none()
        && !args.iter().any(|a| a == "--window");
    let headless = args.iter().any(|a| a == "--headless") || no_display;
    let data_dir = state::data_dir();
    if !headless && activate_running(&data_dir) {
        return;
    }
    let store = Arc::new(Store::open(data_dir).expect("the Drop Air data folder is not writable"));
    remove_leftovers(store.data_dir.clone());

    if headless {
        let runtime = serve(store.clone(), Ui(None)).expect("could not start the local server");
        if std::env::var_os("DROP_AIR_NO_DISCOVERY").is_none() {
            discovery::start(store.clone());
        }
        println!("Drop Air {} on {}", state::VERSION, store.local_url());
        println!("{}", store.public_url());
        runtime.block_on(std::future::pending::<()>());
        return;
    }

    let custom_frame = desktop::prepare(args.iter().any(|a| a == "--native-frame"));
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    desktop::set_app_name();
    let ui = Ui(Some(event_loop.create_proxy()));
    let _runtime = serve(store.clone(), ui.clone()).expect("could not start the local server");
    if std::env::var_os("DROP_AIR_NO_DISCOVERY").is_none() {
        discovery::start(store.clone());
    }

    let open_item = MenuItem::with_id("open", "Open Drop Air", true, None);
    let quit_item = MenuItem::with_id("quit", "Quit Drop Air", true, None);
    let menu = Menu::new();
    let _ = menu.append_items(&[&open_item, &PredefinedMenuItem::separator(), &quit_item]);
    let proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        let _ = proxy.send_event(UserEvent::Menu(event.id.0));
    })));
    let proxy = event_loop.create_proxy();
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            let _ = proxy.send_event(UserEvent::Show);
        }
    }));

    let mut tray = None;
    let mut web_context = WebContext::new(Some(store.data_dir.join("webview")));
    // The window and its browser engine only exist while visible, so hiding to
    // the tray frees their memory.
    let mut view: Option<Desktop> = None;
    let mut hidden_since: Option<Instant> = None;
    let mut test = SelfTest::from_env();
    let proxy = event_loop.create_proxy();

    event_loop.run(move |event, target, control_flow| {
        let mut show = false;
        let mut close = false;
        let mut quit = false;
        match event {
            Event::NewEvents(StartCause::Init) => {
                let (pixels, width, height) = logo_rgba();
                tray = if !tray_available() { None } else {
                    let builder = TrayIconBuilder::new()
                        .with_tooltip(format!("Drop Air {}", state::VERSION))
                        .with_menu(Box::new(menu.clone()))
                        .with_menu_on_left_click(false)
                        .with_icon(tray_icon::Icon::from_rgba(pixels, width, height).expect("tray icon"));
                    desktop::place_tray_icon(builder).build().ok()
                };
                show = true;
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => close = true,
            Event::WindowEvent { event: WindowEvent::Resized(_), .. } => {
                if let Some(view) = &mut view {
                    view.sync_maximized();
                }
            }
            Event::UserEvent(UserEvent::Show) => show = true,
            Event::UserEvent(UserEvent::Attention) => show = view.is_none(),
            Event::UserEvent(UserEvent::Quit) => quit = true,
            Event::UserEvent(UserEvent::Menu(id)) => match id.as_str() {
                "open" => show = true,
                "quit" => quit = true,
                _ => {}
            },
            Event::UserEvent(UserEvent::Page(message)) => {
                if let Some(view) = &mut view {
                    match view.handle(&message) {
                        Page::Close => close = true,
                        Page::Ready(report) => {
                            println!("Drop Air window ready: {report}");
                            test.ready(&report);
                        }
                        Page::Report(report) => test.report(&report),
                        Page::Done => {}
                    }
                }
            }
            _ => {}
        }
        if let Some(view) = &mut view {
            view.check_loaded();
        }
        let step = test.step(view.as_ref());
        show |= step.show;
        if step.quit {
            quit = true;
        }
        if close {
            view = None;
            if tray.is_some() {
                hidden_since = Some(Instant::now());
            } else {
                quit = true;
            }
        }
        if show {
            store.wake();
            hidden_since = None;
            if let Some(view) = &view {
                view.focus();
            } else {
                match Desktop::open(target, &mut web_context, &store.local_url(), proxy.clone(), custom_frame) {
                    Ok(opened) => view = Some(opened),
                    Err(error) => {
                        // No web engine at all: the same page still works in any browser.
                        eprintln!("Drop Air could not open its window: {error}\n{}", desktop::diagnostics());
                        test.fail("window", &error);
                        let _ = open_with_system(&store.local_url());
                    }
                }
            }
        }
        // Hidden long enough: stop sharing, but stay in the tray.
        if view.is_none() && sleep_at(&store, hidden_since).is_some_and(|at| Instant::now() >= at) {
            store.sleep();
            hidden_since = None;
        }
        let next = [sleep_at(&store, hidden_since), view.as_ref().and_then(Desktop::deadline), test.deadline()].into_iter().flatten().min();
        *control_flow = next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil);
        if quit {
            view = None;
            tray = None;
            shutdown(&store);
            *control_flow = if test.failed() { ControlFlow::ExitWithCode(1) } else { ControlFlow::Exit };
        }
    });
}
