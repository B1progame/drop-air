//! The app window: a web view in a tao window.
//!
//! On Linux the web view is put into the window's GTK box, which works on Wayland and X11,
//! and the page draws its own title bar. The page talks to the window through a small
//! message channel that only exists in this window; browsers on other devices have none.

use crate::UserEvent;
use std::time::{Duration, Instant};
use tao::dpi::LogicalSize;
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Icon, ResizeDirection, Window, WindowBuilder};
use tray_icon::TrayIconBuilder;
use wry::{WebContext, WebView, WebViewBuilder};

const BACKGROUND: (u8, u8, u8, u8) = (18, 19, 22, 255);
/// How long the page may take to report before we assume our own title bar did not appear.
const LOAD_TIME: Duration = Duration::from_secs(15);

#[cfg(target_os = "linux")]
const APP_ID: &str = "io.github.B1progame.DropAir";

/// Runs before the window system starts. Returns whether Drop Air draws its own title bar.
pub fn prepare(native_requested: bool) -> bool {
    #[cfg(target_os = "linux")]
    {
        // WebKitGTK's DMA-BUF renderer shows an empty window with the NVIDIA driver and on
        // machines without a render device; elsewhere the graphics card is used.
        if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() && software_rendering() {
            std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
    }
    cfg!(target_os = "linux") && !native_requested && std::env::var_os("DROP_AIR_NATIVE_FRAME").is_none()
}

#[cfg(target_os = "linux")]
fn software_rendering() -> bool {
    let has_render_device = std::fs::read_dir("/dev/dri")
        .map(|entries| entries.flatten().any(|e| e.file_name().to_string_lossy().starts_with("renderD")))
        .unwrap_or(false);
    std::env::var_os("DROP_AIR_SOFTWARE_RENDERING").is_some()
        || std::path::Path::new("/proc/driver/nvidia/version").exists()
        || !has_render_device
}

/// The desktop matches the window to its menu entry and icon by this name.
pub fn set_app_name() {
    #[cfg(target_os = "linux")]
    glib::set_prgname(Some(if std::env::var_os("FLATPAK_ID").is_some() { APP_ID } else { "drop-air" }));
}

/// Inside Flatpak the desktop can only read the tray image from the app's runtime folder.
pub fn place_tray_icon(builder: TrayIconBuilder) -> TrayIconBuilder {
    #[cfg(target_os = "linux")]
    if let (Some(id), Some(run)) = (std::env::var_os("FLATPAK_ID"), std::env::var_os("XDG_RUNTIME_DIR")) {
        return builder.with_temp_dir_path(std::path::Path::new(&run).join("app").join(id));
    }
    builder
}

pub fn diagnostics() -> String {
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| "unset".into());
    if cfg!(windows) {
        return "Install or repair the Microsoft Edge WebView2 Runtime, then start Drop Air again.".into();
    }
    format!(
        "Linux window diagnostics: session={} WAYLAND_DISPLAY={} DISPLAY={} GDK_BACKEND={} desktop={} software_rendering={}\n\
         Needs WebKitGTK 4.1. Try DROP_AIR_SOFTWARE_RENDERING=1, --native-frame, or --headless.",
        var("XDG_SESSION_TYPE"), var("WAYLAND_DISPLAY"), var("DISPLAY"), var("GDK_BACKEND"),
        var("XDG_CURRENT_DESKTOP"), var("WEBKIT_DISABLE_DMABUF_RENDERER"),
    )
}

/// What a message from the page means for the event loop.
pub enum Page {
    Done,
    Close,
    Ready(String),
    Report(String),
}

fn direction(name: &str) -> Option<ResizeDirection> {
    Some(match name {
        "n" => ResizeDirection::North,
        "s" => ResizeDirection::South,
        "e" => ResizeDirection::East,
        "w" => ResizeDirection::West,
        "ne" => ResizeDirection::NorthEast,
        "nw" => ResizeDirection::NorthWest,
        "se" => ResizeDirection::SouthEast,
        "sw" => ResizeDirection::SouthWest,
        _ => return None,
    })
}

pub struct Desktop {
    // Dropped in this order: the web view must go before its window.
    web: WebView,
    window: Window,
    maximized: bool,
    ready: bool,
    load_deadline: Option<Instant>,
}

impl Desktop {
    pub fn open(
        target: &EventLoopWindowTarget<UserEvent>,
        context: &mut WebContext,
        url: &str,
        proxy: EventLoopProxy<UserEvent>,
        custom_frame: bool,
    ) -> Result<Desktop, String> {
        let (pixels, width, height) = crate::logo_rgba();
        let window = WindowBuilder::new()
            .with_title("Drop Air")
            .with_inner_size(LogicalSize::new(1080.0, 860.0))
            .with_min_inner_size(LogicalSize::new(420.0, 560.0))
            .with_theme(Some(tao::window::Theme::Dark))
            .with_background_color(BACKGROUND)
            .with_decorations(!custom_frame)
            .with_window_icon(Icon::from_rgba(pixels, width, height).ok())
            .build(target)
            .map_err(|e| e.to_string())?;
        let script = format!("window.dropAirDesktop = {{ customFrame: {custom_frame} }};");
        let builder = WebViewBuilder::new_with_web_context(context)
            .with_url(url)
            .with_background_color(BACKGROUND)
            .with_initialization_script(script)
            .with_ipc_handler(move |request| {
                // Only our own page may control the window.
                if request.uri().host() == Some("127.0.0.1") {
                    let _ = proxy.send_event(UserEvent::Page(request.into_body()));
                }
            })
            .with_navigation_handler(|url| url.starts_with("http://127.0.0.1:"));

        #[cfg(target_os = "linux")]
        let web = {
            use tao::platform::unix::WindowExtUnix;
            use wry::WebViewBuilderExtUnix;
            let container = window.default_vbox().ok_or("the window has no GTK container")?;
            builder.build_gtk(container)
        };
        #[cfg(not(target_os = "linux"))]
        let web = builder.build(&window);

        Ok(Desktop {
            web: web.map_err(|e| e.to_string())?,
            window,
            maximized: false,
            ready: false,
            load_deadline: Some(Instant::now() + LOAD_TIME),
        })
    }

    pub fn focus(&self) {
        self.window.set_minimized(false);
        self.window.set_visible(true);
        self.window.set_focus();
    }

    pub fn run(&self, script: &str) {
        let _ = self.web.evaluate_script(script);
    }

    pub fn is_maximized(&self) -> bool {
        self.window.is_maximized()
    }

    pub fn restore(&self) {
        self.window.set_minimized(false);
    }

    pub fn sync_maximized(&mut self) {
        let now = self.window.is_maximized();
        if now != self.maximized {
            self.maximized = now;
            self.run(&format!("window.dropAirMaximized && window.dropAirMaximized({now})"));
        }
    }

    pub fn handle(&mut self, message: &str) -> Page {
        let (command, rest) = message.split_once(' ').unwrap_or((message, ""));
        match command {
            "drag" => {
                let _ = self.window.drag_window();
            }
            "resize" => {
                if let Some(direction) = direction(rest) {
                    let _ = self.window.drag_resize_window(direction);
                }
            }
            "min" => self.window.set_minimized(true),
            "max" => self.window.set_maximized(!self.window.is_maximized()),
            "close" => return Page::Close,
            "ready" => {
                self.ready = true;
                self.load_deadline = None;
                self.maximized = false;
                self.sync_maximized();
                return Page::Ready(rest.to_string());
            }
            "report" => return Page::Report(rest.to_string()),
            _ => {}
        }
        Page::Done
    }

    /// Without a working page there is no title bar of our own: give the window back its
    /// normal one so it can still be moved and closed, and say what happened.
    pub fn check_loaded(&mut self) {
        if !self.ready && self.load_deadline.is_some_and(|at| Instant::now() >= at) {
            self.load_deadline = None;
            self.window.set_decorations(true);
            eprintln!("Drop Air: the page did not load in {} seconds.\n{}", LOAD_TIME.as_secs(), diagnostics());
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.load_deadline
    }
}

/// `DROP_AIR_UI_SELFTEST=1` presses the window's own buttons and checks what happens, then
/// quits. The automated tests use it under X11, Wayland and Flatpak.
pub struct SelfTest {
    active: bool,
    cycle: u8,
    stage: u8,
    next: Option<Instant>,
    theme: String,
    failures: u32,
}

#[derive(Default)]
pub struct Step {
    pub show: bool,
    pub quit: bool,
}

const CYCLES: u8 = 4;
const PAUSE: Duration = Duration::from_millis(1500);

impl SelfTest {
    pub fn from_env() -> SelfTest {
        let active = std::env::var_os("DROP_AIR_UI_SELFTEST").is_some();
        SelfTest {
            active,
            cycle: 0,
            stage: 0,
            next: active.then(|| Instant::now() + Duration::from_secs(60)),
            theme: String::new(),
            failures: 0,
        }
    }

    fn check(&mut self, name: &str, passed: bool) {
        println!("selftest {}: {name}", if passed { "ok" } else { "FAIL" });
        if !passed {
            self.failures += 1;
        }
    }

    pub fn fail(&mut self, name: &str, detail: &str) {
        if self.active {
            self.check(&format!("{name} ({detail})"), false);
            self.next = Some(Instant::now());
            self.stage = u8::MAX;
        }
    }

    pub fn failed(&self) -> bool {
        self.failures > 0
    }

    pub fn ready(&mut self, report: &str) {
        if !self.active {
            return;
        }
        let ok = |key: &str| report.contains(&format!("\"{key}\":true"));
        self.check("page rendered with styles and scripts", ok("styles") && ok("api"));
        self.check("title bar matches the frame setting", ok("frame"));
        self.stage = 1;
        self.next = Some(Instant::now() + PAUSE);
    }

    pub fn report(&mut self, report: &str) {
        self.theme = report.to_string();
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.next
    }

    pub fn step(&mut self, view: Option<&Desktop>) -> Step {
        let mut step = Step::default();
        if !self.next.is_some_and(|at| Instant::now() >= at) {
            return step;
        }
        self.next = Some(Instant::now() + PAUSE);
        let click = |view: &Desktop, id: &str| view.run(&format!("document.getElementById('{id}').click()"));
        let theme = "window.ipc.postMessage('report ' + document.documentElement.dataset.theme)";
        let custom = std::env::var_os("DROP_AIR_NATIVE_FRAME").is_none() && cfg!(target_os = "linux");
        match (self.stage, view) {
            (0, _) => {
                self.check("page reported in time", false);
                step.quit = true;
            }
            (1, Some(view)) => {
                if custom {
                    click(view, "winMax");
                }
                self.stage = 2;
            }
            (2, Some(view)) => {
                if custom {
                    self.check("maximize", view.is_maximized());
                    click(view, "winMax");
                }
                self.stage = 3;
            }
            (3, Some(view)) => {
                if custom {
                    self.check("restore", !view.is_maximized());
                }
                click(view, "themeBtn");
                view.run(theme);
                self.stage = 4;
            }
            (4, Some(view)) => {
                let changed = self.theme.clone();
                self.check("theme switches", changed == "light" || changed == "dark");
                click(view, "themeBtn");
                view.run(theme);
                if custom {
                    click(view, "winMin");
                }
                self.stage = 5;
            }
            (5, Some(view)) => {
                view.restore();
                if custom {
                    click(view, "winClose");
                } else {
                    view.run("window.ipc.postMessage('close')");
                }
                self.stage = 6;
            }
            (6, view) => {
                self.check("close hides the window and frees the page", view.is_none());
                self.cycle += 1;
                if self.cycle >= CYCLES {
                    step.quit = true;
                } else {
                    step.show = true;
                    self.stage = 0;
                    self.next = Some(Instant::now() + Duration::from_secs(60));
                }
            }
            _ => {
                self.check("window stayed open", false);
                step.quit = true;
            }
        }
        if step.quit {
            println!("selftest {}: {} window cycles", if self.failures == 0 { "passed" } else { "FAILED" }, self.cycle);
            self.next = None;
        }
        step
    }
}
