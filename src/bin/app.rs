//! `snyvi-app`: the native window, and nothing else.
//!
//! A separate executable rather than a subcommand, because linking a browser
//! engine into the binary links it into every other thing the binary does --
//! `serve`, `send`, `mcp`, `hook` -- and the daemon then carries an engine it
//! never opens. `snyvi app` finds this and hands it a URL; everything else
//! about snyvi stays a static binary that depends on nothing.
//!
//! It therefore needs nothing from the crate: the URL arrives on argv. Run
//! with no argument at all -- a double-clicked `snyvi.app` on macOS, or a bare
//! `snyvi-app` in a terminal -- it hands over to the `snyvi` beside it, which
//! starts the daemon if need be and comes back here with the URL.
//!
//! The URL may also be a `snyvi://` link, which is what the desktop hands
//! this executable when one is clicked anywhere: `snyvi://d/<id>` is the
//! document at `/d/<id>` on the daemon, and `snyvi://` alone is the viewer.
//! Such a link is handed to `snyvi app`, which starts the daemon if it is down,
//! mints the window's capability, and comes back here with an address. Only
//! where there is no `snyvi` to hand it to is it read as an address here.

// A window, not a console program. Without this Windows gives the executable
// a console of its own, and a double-click on the Start menu entry would open
// a black terminal beside the viewer. Output handed down still arrives:
// `snyvi app` passes its own, which is how a terminal and CI read this.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, Once, OnceLock};
use std::time::Duration;

use tauri::{
    image::Image,
    ipc::CapabilityBuilder,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    webview::PageLoadEvent,
    AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

// Named by its path: a file beside this one in src/bin/ is a program of its
// own to cargo.
#[path = "app/windows.rs"]
mod windows;
use windows::Windows;

/// The mark at 256px for the window, and at 32 for the tray -- the largest
/// size still drawn on the pixel grid, and so the crispest thing to hand a
/// tray that will draw it at 16 or 24.
const WINDOW_ICON: &[u8] = include_bytes!("../../icons/256.png");
const TRAY_ICON: &[u8] = include_bytes!("../../icons/tray.png");

/// The key that shows the window from anywhere, or hides it again -- the other
/// half of the tray item, for a reader who would rather not find the tray.
///
/// A key that no desktop's own shell holds: ⌘⇧Space on macOS, where ⌘Space is
/// Spotlight and ⌃Space changes the input source, and Ctrl+Shift+Space on
/// Windows and Linux, where the Super key is the shell's. Some programs use
/// the same chord for something of their own -- a spreadsheet selects its
/// sheet with it -- and a global shortcut wins over a program's, so it is a
/// default and not a decision: `SNYVI_SHORTCUT` names another key, and `0`
/// registers none.
///
/// Spelled per platform rather than as `CmdOrCtrl`, so the line that says it
/// registered names the key the reader will press.
#[cfg(target_os = "macos")]
const SHORTCUT: &str = "Cmd+Shift+Space";
#[cfg(not(target_os = "macos"))]
const SHORTCUT: &str = "Ctrl+Shift+Space";

/// The scheme of a link that opens here rather than in a browser. The same
/// name as the command, so `snyvi://d/<id>` reads as what it is.
const SCHEME: &str = "snyvi";

/// The daemon's port, as `snyvi` itself reads it. Copied rather than shared
/// because this binary links none of that crate.
const DEFAULT_PORT: u16 = 7777;

/// What the page in this window carries on its first URL, so the daemon
/// counts it as a window -- and, from 1.7 on, which window: the page sends
/// the value back on its event stream, and a daemon that has just applied
/// an update relaunches a window older than that update wants. `snyvi app`
/// writes `window=1` on the link it hands over; `stamped` below makes it
/// this.
const WINDOW_MARK: &str = concat!("window=", env!("CARGO_PKG_VERSION"));

/// The window commands the page is allowed, and no others. The frame is the
/// page's: it drags the window by its own header row (Tauri's own handler
/// answers a `data-tauri-drag-region` attribute with the first two commands)
/// and draws the three buttons a title bar had (the next five: leaving full
/// screen too, which the desktop will not maximise out of). The eighth is for
/// `FRAME_CHECK` below; the ninth lets a desk nudge the taskbar when a turn
/// is put on the reader while the window is behind another (#116); the tenth
/// is printing, for Save as PDF (#182) -- `window.print` is the page's own on
/// Linux and Windows, and on macOS Tauri answers it with this command, so
/// without it the button did nothing on a Mac; and the last three are this
/// program's own commands, declared to the ACL in build.rs: `allow_foreground`,
/// and the two a page speaks of organizations with (2.7), `org_window` and
/// `showing`. Those name an organization by its number and never an address,
/// so no page can have a window opened on whatever it likes.
const PAGE_WINDOW_COMMANDS: [&str; 13] = [
    "core:window:allow-start-dragging",
    "core:window:allow-internal-toggle-maximize",
    "core:window:allow-minimize",
    "core:window:allow-toggle-maximize",
    "core:window:allow-close",
    "core:window:allow-is-maximized",
    "core:window:allow-set-fullscreen",
    "core:window:allow-set-decorations",
    "core:window:allow-request-user-attention",
    "core:webview:allow-print",
    "allow-allow-foreground",
    "allow-org-window",
    "allow-showing",
];

/// Let the folder dialog the daemon is about to show come to the front.
///
/// Windows gives the foreground only to a process the reader is working in,
/// or one such a process lets have it. The dialog's is neither: the detached
/// daemon starts it, so it opened behind this window and the reader saw a
/// click do nothing. This window is in front -- the reader just clicked in it
/// -- so the page asks it to pass that on, once, just before it asks the
/// daemon. The page names no path and gets nothing back; the dialog is still
/// the daemon's.
#[tauri::command]
fn allow_foreground() {
    #[cfg(windows)]
    // SAFETY: no pointers; it only changes which process may take the
    // foreground next, and fails harmlessly when this one is not in front.
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
        AllowSetForegroundWindow(ASFW_ANY);
    }
}

/// Run in the page once it has loaded: a page with a drag region carries the
/// frame itself, and the window draws none; a page without one gets the
/// system's frame back, since it cannot be moved by any other means.
///
/// The page and this window come from different processes, and the daemon
/// serving the page can be older than the window showing it -- upgraded on
/// disk, not yet restarted. Deciding here, from what the page actually is
/// rather than what it is expected to be, means a window is never left with
/// no title bar and nothing to drag.
const FRAME_CHECK: &str = "window.__TAURI_INTERNALS__.invoke('plugin:window|set_decorations', \
    { value: !document.querySelector('[data-tauri-drag-region]') })";

/// What the window remembers between runs: where it was, how big, whether
/// maximised. Not whether it had a frame -- that is decided afresh each run,
/// by `FRAME_CHECK` and the page, and a saved answer would outlive it. A
/// window that once ran frameless would otherwise come back frameless under
/// a build whose page cannot draw the buttons, with no bar and no way to
/// close it.
const REMEMBERED: tauri_plugin_window_state::StateFlags =
    tauri_plugin_window_state::StateFlags::from_bits_truncate(
        tauri_plugin_window_state::StateFlags::all().bits()
            & !tauri_plugin_window_state::StateFlags::DECORATIONS.bits()
            & !tauri_plugin_window_state::StateFlags::FULLSCREEN.bits(),
    );

fn main() {
    let (parsed, quit) = target();
    // The origin the window reads from, kept before the URL is handed to the
    // builder. Every navigation is measured against it below.
    let home = parsed.origin().ascii_serialization();
    let shortcut = shortcut_wanted();
    let run = plugins(shortcut.is_some())
        .setup(move |app| {
            if quit {
                std::process::exit(0);
            }
            let handle = app.handle();
            app.manage(Open::new(handle, home, &parsed));
            allow_page(app);
            open_windows(handle, parsed)?;
            // A tray is an addition, not a precondition. On Linux it is loaded
            // at runtime rather than linked, so a machine without
            // libayatana-appindicator has none -- and a window is still worth
            // far more than no window.
            match tray(handle) {
                Ok(()) => drop(app.state::<Open>().tray.set(())),
                Err(e) => eprintln!("snyvi-app: no tray icon ({e})"),
            }

            if let Some(key) = &shortcut {
                match app.global_shortcut().register(key.as_str()) {
                    Ok(()) => eprintln!("snyvi-app: {key} shows or hides snyvi from anywhere"),
                    // Another program holds the key, or the display has no
                    // way to grant one. The tray still shows the window, and
                    // so does running `snyvi app` again.
                    Err(e) => eprintln!("snyvi-app: no global shortcut ({key}: {e})"),
                }
            }

            // Off the main thread: it runs the desktop's own tools, and the
            // window should not wait on them. Nothing on macOS, where the
            // scheme is declared in the bundle's Info.plist and cannot be
            // claimed at runtime.
            #[cfg(any(target_os = "linux", windows))]
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || claim_scheme(&handle));
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            allow_foreground,
            org_window,
            showing
        ])
        .build(tauri::generate_context!());
    let app = match run {
        Ok(app) => app,
        Err(e) => {
            eprintln!("snyvi-app: {e}");
            std::process::exit(1);
        }
    };
    app.run(|_app, _event| {
        // A `snyvi://` link on macOS arrives here, from the desktop, whether
        // the app was running or was started for it -- there is no argv for
        // a link on macOS. Anything else on the run loop is Tauri's own.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Opened { urls } = _event {
            match urls.into_iter().find(|u| u.scheme() == SCHEME) {
                Some(u) => go(_app, u),
                None => reveal_all(_app),
            }
        }
        // The plugin saves every window on the way out, before this runs;
        // what it wrote is put inside the work area if it covers a monitor
        // (`keep_inside`).
        if matches!(_event, tauri::RunEvent::Exit) {
            #[cfg(target_os = "linux")]
            keep_inside(_app, None);
            // In the order they were used in, which is not written as it
            // changes: the last is the one in front at the next start.
            if let Some(open) = _app.try_state::<Open>() {
                open.save();
            }
        }
    });
}

/// The address the window opens on, from argv, and whether this run is
/// `--quit`. A `snyvi://` link is handed to `snyvi app` here, which never
/// returns.
fn target() -> (tauri::Url, bool) {
    let url = match std::env::args().nth(1) {
        Some(u) => u,
        None => hand_to_snyvi(None),
    };
    // `--quit` is the daemon asking the window that is up to go, so that a
    // newer one can be started in its place after an update. The
    // single-instance plugin below carries the word to that window and ends
    // this process; with no window up there is nothing to do, and this one
    // ends in setup, before a window is made.
    let quit = url == "--quit";
    let url = if quit { base_url(None) } else { url };
    // The caller checks for a display too, and falls back to a browser when
    // there is none. Checked again here because this is also reachable
    // directly. Linux only: elsewhere a desktop session is the only way this
    // is reached. It cannot share `snyvi`'s copy of the check -- this binary
    // links none of that crate, which is the point of it being separate.
    #[cfg(target_os = "linux")]
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("snyvi-app: no display server");
        std::process::exit(3);
    }
    let parsed: tauri::Url = match url.parse() {
        Ok(u) => u,
        Err(e) => {
            eprintln!("snyvi-app: {url}: {e}");
            std::process::exit(2);
        }
    };
    // A `snyvi://` link goes to `snyvi app` whenever there is one to go to.
    //
    // It needs a daemon to be read against, and a window opened from it needs a
    // capability -- and minting one takes the write token, which this binary
    // cannot read, because it links none of that crate and that is the point of
    // it being separate. `snyvi app` holds both: it starts the daemon if it is
    // down, mints, and comes back here with an address. A window already up is
    // reached before any of this, by the single-instance plugin below, and it
    // has held its own capability since it opened.
    //
    // The hand-off used to happen only when the daemon was down. Doing it
    // whenever it can costs an exec and buys the window its panes. Falling
    // through -- no `snyvi` beside this executable -- reads the link here, as
    // before, and opens a window with no capability and so no panes.
    let parsed = stamped(if parsed.scheme() == SCHEME {
        if snyvi_binary().is_some() || !daemon_up() {
            hand_to_snyvi(Some(&url));
        }
        resolve(&parsed, &base_url(None))
    } else {
        parsed
    });
    (parsed, quit)
}

/// The runtime with its plugins: one program per user, the remembered
/// geometry, `snyvi://` links, and the global key when one is wanted.
fn plugins(shortcut: bool) -> tauri::Builder<tauri::Wry> {
    let builder = tauri::Builder::default()
        // Before every other plugin, which is what this one requires: it has
        // to answer for a second process before that process builds anything.
        //
        // A second `snyvi app` means "show me the viewer", not "open another
        // one" -- and it is a likely thing to type now that closing the window
        // only hides it, which would otherwise leave two tray icons behind.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if argv.get(1).map(String::as_str) == Some("--quit") {
                app.exit(0);
                return;
            }
            match argv.get(1).and_then(|u| u.parse::<tauri::Url>().ok()) {
                Some(u) => go(app, u),
                None => reveal_all(app),
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(REMEMBERED)
                .build(),
        )
        .plugin(tauri_plugin_deep_link::init());
    // Only when a key is wanted: the plugin opens the display's hotkey
    // interface as it loads, and a failure there is fatal to the whole window,
    // which a shortcut is never worth. The key itself is registered in setup
    // below, where its failure is a line and not an exit.
    match shortcut {
        true => builder.plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _key, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    toggle(app);
                })
                .build(),
        ),
        false => builder,
    }
}

/// The windows this program has open, and what a new one needs: kept by the
/// runtime, reached from every event and command.
struct Open {
    list: Mutex<Windows>,
    /// Held while a window is looked for and made, so two asks for one
    /// organization at once are one window.
    making: Mutex<()>,
    /// The capability this program was opened with, for its later windows. A
    /// link that brings a newer one -- the daemon had lost sight of the
    /// window -- replaces it.
    cap: Mutex<Option<String>>,
    /// The daemon's origin.
    home: String,
    /// Where the list is kept between runs.
    file: Option<PathBuf>,
    /// Set once there is a tray to hide a window in.
    tray: OnceLock<()>,
}

/// A lock whose holder panicked still guards a list that can be read.
fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Open {
    fn new(app: &AppHandle, home: String, first: &tauri::Url) -> Open {
        // By port, since an organization's number is one daemon's: a window
        // tried on another daemon must not say what this one opens on.
        let port = first.port().unwrap_or(DEFAULT_PORT);
        let name = match port {
            DEFAULT_PORT => "windows.json".to_string(),
            p => format!("windows-{p}.json"),
        };
        let file = app.path().app_config_dir().ok().map(|d| d.join(name));
        let saved = file.as_ref().and_then(|f| std::fs::read(f).ok());
        Open {
            list: Mutex::new(Windows::read(&saved.unwrap_or_default())),
            making: Mutex::new(()),
            cap: Mutex::new(windows::capability(first)),
            home,
            file,
            tray: OnceLock::new(),
        }
    }

    /// The list on disk, whole or not at all. A failure costs the next start
    /// its windows and is not worth more than a line.
    fn save(&self) {
        let Some(file) = &self.file else { return };
        let json = held(&self.list).json();
        let tmp = file.with_extension("tmp");
        let write = || {
            file.parent().map_or(Ok(()), std::fs::create_dir_all)?;
            std::fs::write(&tmp, json)?;
            std::fs::rename(&tmp, file)
        };
        if let Err(e) = write() {
            eprintln!("snyvi-app: could not keep which windows are open ({e})");
        }
    }

    /// The address of a window's first page: Today, on its organization.
    fn address(&self, org: Option<i64>) -> tauri::Url {
        let cap = match held(&self.cap).as_deref() {
            Some(c) => format!("#cap={c}"),
            None => String::new(),
        };
        let url = format!("{}/?{WINDOW_MARK}{cap}", self.home);
        windows::on_org(url.parse().expect("the daemon's address"), org)
    }
}

/// The windows there were, and the page `first` in the one it belongs in: the
/// one showing its organization, else the one used last, which is also the
/// one that comes to the front. With none saved, one window, as ever.
fn open_windows(app: &AppHandle, first: tauri::Url) -> tauri::Result<()> {
    let open = app.state::<Open>();
    let (first, to) = windows::heading(first);
    let (all, target) = {
        let mut list = held(&open.list);
        if list.all().is_empty() {
            list.add(None, "");
        }
        let target = list.for_link(to).unwrap_or(windows::FIRST).to_string();
        (list.all().to_vec(), target)
    };
    for w in &all {
        let url = if w.label == target {
            windows::on_org(first.clone(), w.org)
        } else {
            open.address(w.org)
        };
        if let Err(e) = window(app, &w.label, &w.name, url) {
            // The one asked for is what this run is for; another is not.
            if w.label == target {
                return Err(e);
            }
            eprintln!("snyvi-app: {}: {e}", w.label);
            held(&open.list).remove(&w.label);
        }
    }
    if all.len() > 1 {
        if let Some(w) = app.get_webview_window(&target) {
            reveal(&w);
        }
    }
    Ok(())
}

/// A page asks for an organization's window (2.7). One that is open comes
/// forward, on `desk` when one is named; with none open, one is made when
/// `make` says so. True when another window has it now, so the page has
/// nothing left to do; false when it is this page's own to show.
///
/// Async, so it does not run on the main thread: making a window from a
/// command that does waits on itself on Windows.
#[tauri::command]
async fn org_window(
    app: AppHandle,
    window: WebviewWindow,
    org: i64,
    name: String,
    desk: Option<i64>,
    make: bool,
) -> bool {
    let open = app.state::<Open>();
    let _one = held(&open.making);
    let there = held(&open.list).of(org).map(str::to_string);
    if let Some(label) = there {
        if label == window.label() {
            return false;
        }
        if let Some(w) = app.get_webview_window(&label) {
            if let Some(d) = desk {
                let _ = w.eval(format!(
                    "dispatchEvent(new CustomEvent('snyvi-go',{{detail:{d}}}))"
                ));
            }
            reveal(&w);
            return true;
        }
        // Listed and not there: a window that went without closing.
        held(&open.list).remove(&label);
    }
    if !make {
        return false;
    }
    let Some(label) = held(&open.list).add(Some(org), &name) else {
        return false;
    };
    let fresh = !has_place(&app, &label);
    match self::window(&app, &label, &name, open.address(Some(org))) {
        Ok(w) => {
            if fresh {
                beside(&w, &window);
            }
            reveal(&w);
            open.save();
            tell(&app);
            true
        }
        Err(e) => {
            eprintln!("snyvi-app: no window for {name} ({e})");
            held(&open.list).remove(&label);
            false
        }
    }
}

/// A page says which organization its window shows, by number and by the name
/// for its title. It hears back whether another window has that one already
/// (`taken`), what the others show, and whether this is the window used last
/// (`lead`), which is the one that says what belongs to no window.
#[tauri::command]
fn showing(app: AppHandle, window: WebviewWindow, org: i64, name: String) -> serde_json::Value {
    let open = app.state::<Open>();
    let label = window.label();
    let (ok, moved) = {
        let mut list = held(&open.list);
        let was = list.clone();
        let ok = list.show(label, org, &name);
        (ok, *list != was)
    };
    if ok {
        let _ = window.set_title(&windows::title(&name));
    }
    if moved {
        open.save();
        tell(&app);
    }
    let mut said = heard(&held(&open.list), label);
    said["taken"] = (!ok).into();
    said
}

/// What a window's page is told of the others.
fn heard(list: &Windows, label: &str) -> serde_json::Value {
    serde_json::json!({ "others": list.others(label), "lead": list.last() == Some(label) })
}

/// Every page told how the windows stand now, after one opened, closed,
/// changed organization or came to the front.
fn tell(app: &AppHandle) {
    let list = held(&app.state::<Open>().list).clone();
    for w in list.all() {
        if let Some(there) = app.get_webview_window(&w.label) {
            let _ = there.eval(format!(
                "dispatchEvent(new CustomEvent('snyvi-windows',{{detail:{}}}))",
                heard(&list, &w.label)
            ));
        }
    }
}

/// Whether a window of this label has a place saved from another day.
fn has_place(app: &AppHandle, label: &str) -> bool {
    use tauri_plugin_window_state::AppHandleExt;
    app.path()
        .app_config_dir()
        .ok()
        .and_then(|d| std::fs::read(d.join(app.filename())).ok())
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .is_some_and(|all| all.get(label).is_some())
}

/// A window with no place of its own yet goes a step down and right of the
/// one it was opened from: put exactly over it, as a desktop that centres new
/// windows does, two windows look like one that changed.
fn beside(w: &WebviewWindow, from: &WebviewWindow) {
    if from.is_maximized().unwrap_or(true) {
        return;
    }
    if let (Ok(at), Ok(scale)) = (from.outer_position(), from.scale_factor()) {
        let step = (48.0 * scale) as i32;
        let _ = w.set_position(tauri::PhysicalPosition::new(at.x + step, at.y + step));
    }
}

/// The page may run the window commands above, in any of the windows, and
/// only from the daemon's origin -- the one place a window ever shows, as the
/// navigation rule says. Granted here, at run time, because that origin is
/// only known once the program is given its URL; a capability file would have
/// to guess the port. Before any window exists, so no page is ever ahead of
/// its permission.
fn allow_page(app: &tauri::App) {
    let mut cap = CapabilityBuilder::new("page-frame")
        .local(false)
        .remote(app.state::<Open>().home.clone())
        .windows([windows::FIRST, "w*"]);
    for permission in PAGE_WINDOW_COMMANDS {
        cap = cap.permission(permission);
    }
    if let Err(e) = app.add_capability(cap) {
        eprintln!("snyvi-app: the page cannot drag or close the window ({e})");
    }
}

/// A window: kept on the daemon's origin, framed or not as asked, titled with
/// its organization, and back at the size and place its label had.
fn window(
    app: &AppHandle,
    label: &str,
    name: &str,
    url: tauri::Url,
) -> tauri::Result<WebviewWindow> {
    use tauri_plugin_window_state::WindowExt;
    let home = app.state::<Open>().home.clone();
    let at_home = home.clone();
    let frame = frame_wanted();
    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::External(url))
        .title(windows::title(name))
        .inner_size(1280.0, 860.0)
        .min_inner_size(480.0, 320.0)
        // No title bar of the system's: the page's own header row is
        // the drag region and carries the window buttons, so the app
        // stops being a web page in a frame. The edges still resize
        // the window; the runtime does that itself for an undecorated
        // window. `SNYVI_FRAME=1` keeps the system's frame.
        .decorations(frame);
    // On macOS the frame stays and the title bar goes transparent
    // instead, so the traffic lights are the system's own and sit
    // over the page's header, where the page leaves room for them.
    #[cfg(target_os = "macos")]
    let builder = match frame {
        true => builder,
        false => builder
            .decorations(true)
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true),
    };
    // On Windows the runtime's own file-drop handler swallows every drop
    // before WebView2 hands it to the page, so a picture dropped on a panel
    // or a note never arrived. Nothing here listens for the runtime's drop
    // event; the page's own `drop` handlers take it.
    #[cfg(windows)]
    let builder = builder.disable_drag_drop_handler();
    let w = builder
        // The web belongs in a browser. This window has no address bar
        // and no Back button -- Back is the page's own key handler, and
        // a page from somewhere else does not have it -- so a link
        // followed here would strand the reader on a site with no way
        // home but the tray. Anything off the daemon's origin is handed
        // to the desktop instead and the window stays where it was.
        .on_navigation(move |url| {
            if stays_home(url, &at_home) {
                return true;
            }
            hand_to_desktop(url.as_str());
            false
        })
        // `window.open` and `target="_blank"`, which the engine treats
        // as a request for a second window rather than a navigation.
        // A window of snyvi's is an organization's (`org_window`), and a
        // page cannot ask for one this way, so these go to the desktop too --
        // including the viewer's own "Open source", whose raw text is
        // a thing to read beside snyvi rather than inside it.
        .on_new_window(|url, _features| {
            hand_to_desktop(url.as_str());
            tauri::webview::NewWindowResponse::Deny
        })
        // Download (#183): the page's button, its `d` and the ↓ on a
        // picture, a film or a song are links with `download` on them. A
        // browser has its own downloads; this window had none of its own:
        // macOS's engine drops a download no handler is there to take, and
        // WebKitGTK saved it wherever its default said and told nobody.
        .on_download(downloads(home))
        // Every page, not only the first: the window navigates, and
        // each page it lands on is asked the same question. Not on
        // macOS, where the frame is never taken away.
        .on_page_load(move |w, payload| {
            if cfg!(target_os = "macos") || frame {
                return;
            }
            if payload.event() == PageLoadEvent::Finished {
                let _ = w.eval(FRAME_CHECK);
            }
        })
        .icon(Image::from_bytes(WINDOW_ICON)?)?
        .build()?;
    // On the main thread, whichever thread made it. The plugin holds a lock of
    // its own while it asks the main thread for the monitors, and the main
    // thread takes the same lock as a new window is ready: from a command's
    // thread, the second window stopped the whole program (2.7).
    let (handle, made) = (app.clone(), w.clone());
    app.run_on_main_thread(move || {
        // Size and position from the last run, saved by the plugin on close.
        let _ = made.restore_state(REMEMBERED);
        #[cfg(target_os = "linux")]
        keep_inside(&handle, Some(&made));
        #[cfg(target_os = "linux")]
        paste_pictures(&made);
        watch(&made);
    })?;
    Ok(w)
}

/// Linux: a window saved as big as its monitor comes back at its first-run
/// size, in the middle of the monitor's work area, maximised again if it was,
/// and is never saved that big again.
///
/// The window has no frame of the system's (`.decorations(frame)` above),
/// and mutter, GNOME's window manager, takes an undecorated window that
/// exactly covers a monitor for a full-screen program of the old kind, from
/// before a program could ask for full screen, and stacks it over the top
/// bar and the dock. On a 1920x1080 screen whose work area is 1920x1051
/// under GNOME's 29 px top bar, the reader lost the bar, its clock and the
/// dock (hidden on its own, it never came up over the window either), and
/// nothing but a resize gave them back.
///
/// The size came from the window-state plugin. It notes the window's size
/// every time it changes, so a window that was really full screen -- a
/// diagram's or a page's fill asks the engine for full screen -- and was
/// closed or quit that way left 1920x1080 at 0,0 in the file, and every run
/// after opened at it. Leaving SIZE and POSITION out of the save would not
/// keep the size before: the plugin has the full-screen one in its memory by
/// then, from the resize, and a save writes all of its memory. So the file
/// is put right after each save, and the window after the restore.
///
/// Read from the file and not from the window: on Linux a size asked for a
/// moment ago arrives later, with the window manager's answer, and right
/// after the restore the window still reports the size it opened at.
/// `w` is the window to move as well, on the way in, and the only one looked
/// at; on the way out the file is enough, for every window in it.
///
/// Not the work area itself: on a monitor with no panel of GNOME's -- the
/// one that is not primary, where the top bar is not -- the work area is the
/// whole monitor, and a window put there is the same full-screen one again
/// (the 1.54 review, on two monitors). A window of ordinary size that mutter
/// maximises is another thing to it: maximised, under the bar.
#[cfg(target_os = "linux")]
fn keep_inside(handle: &tauri::AppHandle, w: Option<&WebviewWindow>) {
    use tauri_plugin_window_state::AppHandleExt;
    let Ok(dir) = handle.path().app_config_dir() else {
        return;
    };
    let path = dir.join(handle.filename());
    let Some(mut all) = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
    else {
        return;
    };
    let mut moved = Vec::new();
    for (label, saved) in all.as_object_mut().into_iter().flatten() {
        if w.is_none_or(|w| w.label() == label) {
            moved.extend(put_inside(handle, saved));
        }
    }
    if moved.is_empty() {
        return;
    }
    if let Ok(bytes) = serde_json::to_vec_pretty(&all) {
        let _ = std::fs::write(&path, bytes);
    }
    // Out of the maximised state first, or the window manager keeps the
    // geometry it had and ignores the new one; back into it after, if that
    // is how the reader left it.
    if let (Some(w), Some((x, y, width, height, maximized))) = (w, moved.pop()) {
        let _ = w.unmaximize();
        let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
        let _ = w.set_size(tauri::PhysicalSize::new(width, height));
        if maximized {
            let _ = w.maximize();
        }
    }
}

/// One window's saved state moved inside the work area of the monitor it is
/// on, when it covers it: where it went, how big, and whether it is maximised.
#[cfg(target_os = "linux")]
fn put_inside(
    handle: &tauri::AppHandle,
    saved: &mut serde_json::Value,
) -> Option<(i32, i32, u32, u32, bool)> {
    let m = monitor_of(handle, saved)?;
    let (size, area) = (m.size(), m.work_area());
    let rect = (
        area.position.x,
        area.position.y,
        area.size.width,
        area.size.height,
    );
    let (x, y, width, height) = uncover(saved, (size.width, size.height), rect)?;
    let maximized = saved.get("maximized").and_then(serde_json::Value::as_bool) == Some(true);
    Some((x, y, width, height, maximized))
}

/// The monitor a saved window sits on: the one holding its middle, or the
/// primary one when none does (a monitor since unplugged).
#[cfg(target_os = "linux")]
fn monitor_of(handle: &tauri::AppHandle, saved: &serde_json::Value) -> Option<tauri::Monitor> {
    let n = |k: &str| {
        saved
            .get(k)
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(0)
    };
    let (cx, cy) = (n("x") + n("width") / 2, n("y") + n("height") / 2);
    let holds = |m: &tauri::Monitor| {
        let (p, s) = (m.position(), m.size());
        let (x, y) = (i64::from(p.x), i64::from(p.y));
        cx >= x && cy >= y && cx < x + i64::from(s.width) && cy < y + i64::from(s.height)
    };
    handle
        .available_monitors()
        .ok()?
        .into_iter()
        .find(holds)
        .or_else(|| handle.primary_monitor().ok().flatten())
}

/// Whether a window of `size` covers a monitor of `monitor`: as wide and as
/// tall, or more. A monitor that reports no size is covered by nothing.
#[cfg(any(target_os = "linux", test))]
fn covers(size: (u32, u32), monitor: (u32, u32)) -> bool {
    monitor.0 > 0 && monitor.1 > 0 && size.0 >= monitor.0 && size.1 >= monitor.1
}

/// The plugin's saved state for one window, moved into the work area `area`
/// (x, y, width, height) when it covers its monitor. True when it was moved.
/// Both positions go, the one it had and the one before it was maximised,
/// since a maximised window is put back at the second.
#[cfg(any(target_os = "linux", test))]
fn uncover(
    saved: &mut serde_json::Value,
    monitor: (u32, u32),
    area: (i32, i32, u32, u32),
) -> Option<(i32, i32, u32, u32)> {
    let n = |k: &str| {
        saved
            .get(k)
            .and_then(serde_json::Value::as_u64)
            .map_or(0, |v| u32::try_from(v).unwrap_or(u32::MAX))
    };
    if !covers((n("width"), n("height")), monitor) {
        return None;
    }
    let o = saved.as_object_mut()?;
    let (ax, ay, aw, ah) = area;
    let (width, height) = (FIRST_SIZE.0.min(aw), FIRST_SIZE.1.min(ah));
    let x = ax + i32::try_from((aw - width) / 2).unwrap_or(0);
    let y = ay + i32::try_from((ah - height) / 2).unwrap_or(0);
    for (k, v) in [("x", x), ("y", y), ("prev_x", x), ("prev_y", y)] {
        o.insert(k.into(), v.into());
    }
    o.insert("width".into(), width.into());
    o.insert("height".into(), height.into());
    Some((x, y, width, height))
}

/// The window's size on a first run (`inner_size` in `window`), and the one
/// a monitor-sized save is put back to.
#[cfg(any(target_os = "linux", test))]
const FIRST_SIZE: (u32, u32) = (1280, 860);

/// What a window's events mean: one that comes to the front is the one used
/// last, and one that is closed goes, or is hidden when it is the only one.
fn watch(w: &WebviewWindow) {
    let window = w.clone();
    w.on_window_event(move |event| match event {
        WindowEvent::Focused(true) => {
            let app = window.app_handle();
            if held(&app.state::<Open>().list).used(window.label()) {
                tell(app);
            }
        }
        WindowEvent::CloseRequested { api, .. } => closing(&window, api),
        _ => {}
    });
}

/// Closing one of several closes it, and its web process gives its memory
/// back; its agents are the daemon's and run on. Closing the only one hides
/// it when there is a tray to bring it back.
fn closing(window: &WebviewWindow, api: &tauri::CloseRequestApi) {
    use tauri_plugin_window_state::AppHandleExt;
    let app = window.app_handle();
    let open = app.state::<Open>();
    let more = held(&open.list)
        .all()
        .iter()
        .any(|w| w.label != window.label() && app.get_webview_window(&w.label).is_some());
    // The last one stays listed either way: it is what the next start opens.
    if !more && open.tray.get().is_none() {
        return;
    }
    // Written now rather than on exit, because by then the window is gone, or
    // hidden and with no geometry worth saving.
    let _ = app.save_window_state(REMEMBERED);
    #[cfg(target_os = "linux")]
    keep_inside(app, None);
    if more {
        held(&open.list).remove(window.label());
        open.save();
        tell(app);
        return;
    }
    // Closing the last puts snyvi away rather than ending it. Showing a
    // hidden window is instant; starting a browser engine is the ~150 ms this
    // avoids paying again, and the tray is there to bring it back.
    //
    // Only when there is a tray, though: hiding the window with nothing to
    // click would leave snyvi running with no way back to it.
    api.prevent_close();
    let _ = window.hide();
    said_where_it_went();
}

/// A link from outside -- `snyvi open`, a notification, a `snyvi://` link --
/// in the window it belongs in, which comes to the front.
fn go(app: &AppHandle, url: tauri::Url) {
    // Asked before there is a window: this run opens on its own address.
    let Some(open) = app.try_state::<Open>() else {
        return;
    };
    let (url, to) = windows::heading(url);
    if let Some(cap) = windows::capability(&url) {
        *held(&open.cap) = Some(cap);
    }
    // Plain `snyvi app` asks for snyvi and not for a page: every window that
    // was put away comes back, the one used last in front.
    if to.is_none() && url.path() == "/" && url.query().is_none() {
        reveal_all(app);
    }
    let label = held(&open.list).for_link(to).map(str::to_string);
    let there = label.and_then(|l| app.get_webview_window(&l));
    if let Some(w) = there.or_else(|| app.webview_windows().into_values().next()) {
        open_in(&w, url);
        reveal(&w);
    }
}

/// Show a URL in the window: a `snyvi://` link as the daemon's address for
/// it, anything else as it is.
fn open_in(w: &WebviewWindow, url: tauri::Url) {
    let url = if url.scheme() == SCHEME {
        resolve(&url, &base_url(Some(w)))
    } else {
        url
    };
    let url = match w.url() {
        Ok(now) => windows::catching(url, &now),
        Err(_) => url,
    };
    let _ = w.navigate(url);
}

/// The mark on a link, whatever it said when the link was made, carries this
/// window's version from here: `snyvi app` writes `window=1`, and the page
/// keeps the value for its session and sends it on its event stream.
fn stamped(mut url: tauri::Url) -> tauri::Url {
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if !pairs.iter().any(|(k, _)| k == "window") {
        return url;
    }
    {
        let mut q = url.query_pairs_mut();
        q.clear();
        for (k, v) in &pairs {
            if k == "window" {
                q.append_pair("window", env!("CARGO_PKG_VERSION"));
            } else {
                q.append_pair(k, v);
            }
        }
    }
    url
}

/// A `snyvi://` link as the address it stands for on the daemon:
/// `snyvi://d/<id>` is `<base>/d/<id>`, `snyvi://` alone is the viewer, and a
/// query rides along. So does a fragment: `snyvi://d/x#L4-L9` is a link to a
/// line range, and dropping the fragment -- which this did -- opened the
/// document at the top instead. The window's mark is added, since where a link
/// opens here is a window; the page keeps the mark for its session and drops it
/// from the address, so one more copy of it does no harm.
fn resolve(link: &tauri::Url, base: &str) -> tauri::Url {
    let mut path = String::new();
    if let Some(host) = link.host_str().filter(|h| !h.is_empty()) {
        path.push('/');
        path.push_str(host);
    }
    path.push_str(link.path());
    if path.is_empty() {
        path.push('/');
    }
    let frag = match link.fragment() {
        Some(f) => format!("#{f}"),
        None => String::new(),
    };
    let url = match link.query() {
        Some(q) => format!("{base}{path}?{q}&{WINDOW_MARK}{frag}"),
        None => format!("{base}{path}?{WINDOW_MARK}{frag}"),
    };
    url.parse()
        .unwrap_or_else(|_| format!("{base}/").parse().expect("base url"))
}

/// Where the daemon is: the origin of what the window is showing, when there
/// is a window, since that is the daemon it has been reading from; else the
/// address `snyvi` would compute, from `SNYVI_PORT` or the default.
fn base_url(w: Option<&WebviewWindow>) -> String {
    if let Some(u) = w.and_then(|w| w.url().ok()) {
        if u.scheme().starts_with("http") {
            return u.origin().ascii_serialization();
        }
    }
    format!("http://127.0.0.1:{}", port())
}

fn port() -> u16 {
    std::env::var("SNYVI_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(DEFAULT_PORT)
}

/// A screenshot pasted into the page, on Linux. WebKitGTK gives a page's paste
/// event the clipboard's text and file paths and never an image -- a PNG on
/// the clipboard arrives as a paste with nothing in it, and
/// `navigator.clipboard.read()` is refused -- so a picture could not be pasted
/// onto a desk note in this window, while it could in a browser tab beside it.
///
/// The window reads it instead, on the key and only on the key: Ctrl+V with
/// an image and no text on the clipboard is handed to the page as a
/// `snyvi-paste-image` event carrying the picture as a PNG `data:` URL. The
/// page decides whether anything there takes a picture. Nothing is held back
/// from the engine, which pastes as it always did, and the page is given no
/// command of its own that could read the clipboard when nobody pasted.
/// macOS and Windows hand the page the image themselves.
#[cfg(target_os = "linux")]
fn paste_pictures(w: &WebviewWindow) {
    use gtk::gdk::{keys::constants as key, Atom, ModifierType, SELECTION_CLIPBOARD};
    use gtk::prelude::*;
    let page = w.clone();
    let _ = w.with_webview(move |view| {
        view.inner().connect_key_press_event(move |_, ev| {
            if ev.state().contains(ModifierType::CONTROL_MASK) && ev.keyval().to_lower() == key::v {
                let page = page.clone();
                // What is on offer first: copied text with a picture beside it
                // -- a part of a web page -- is the engine's paste, not this.
                // Asynchronous both times, so a slow clipboard owner never
                // holds up the window.
                gtk::Clipboard::get(&SELECTION_CLIPBOARD).request_contents(&Atom::intern("TARGETS"), move |clip, offer| {
                    if !offer.targets_include_image(false) || offer.targets_include_text() {
                        return;
                    }
                    clip.request_image(move |_, pic| {
                        let Some(png) = pic.and_then(|p| p.save_to_bufferv("png", &[]).ok()) else {
                            return;
                        };
                        let url = format!("data:image/png;base64,{}", gtk::glib::base64_encode(&png));
                        let _ = page.eval(format!("dispatchEvent(new CustomEvent('snyvi-paste-image', {{ detail: '{url}' }}))"));
                    });
                });
            }
            gtk::glib::Propagation::Proceed
        });
    });
}

/// Whether anything answers on the daemon's port. A connection and nothing
/// more: the question is whether to start one, not what it says.
fn daemon_up() -> bool {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port()));
    std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok()
}

/// Make this executable the desktop's handler for `snyvi://`, unless a
/// package's own desktop entry already is. The .deb installs one that says
/// `snyvi app %u`; a tarball or a zip installs nothing, and this is what
/// makes the links work for it too. Written once per launch, to a handler
/// entry of the plugin's own in the user's applications directory (Linux)
/// or the user's registry classes (Windows), and rewritten only when the
/// executable has moved.
#[cfg(any(target_os = "linux", windows))]
fn claim_scheme(app: &tauri::AppHandle) {
    use tauri_plugin_deep_link::DeepLinkExt;
    #[cfg(target_os = "linux")]
    {
        // What the desktop opens the scheme with now. Empty when nothing is
        // registered; the plugin's own handler entry when this ran before;
        // anything else is a choice -- the package's entry, or the reader's
        // own -- and is left as it is.
        let owner = std::process::Command::new("xdg-mime")
            .args(["query", "default", &format!("x-scheme-handler/{SCHEME}")])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();
        if !owner.is_empty() && !owner.contains("snyvi-app-handler") {
            return;
        }
    }
    #[cfg(windows)]
    if app.deep_link().is_registered(SCHEME).unwrap_or(false) {
        return;
    }
    if let Err(e) = app.deep_link().register(SCHEME) {
        eprintln!("snyvi-app: {SCHEME}:// links will not open here ({e})");
    }
}

/// Whether a URL is somewhere this window should go itself.
///
/// The daemon's own origin is snyvi, and everything else is the web. `about:`
/// is the engine's own -- a frame with nothing in it yet, or the blank page a
/// webview starts on -- and is not a place a reader can be stranded, so it is
/// not handed to a browser either.
fn stays_home(url: &tauri::Url, home: &str) -> bool {
    url.scheme() == "about" || url.origin().ascii_serialization() == home
}

/// What the window does with a download (#183): one of the daemon's own
/// files goes into the reader's Downloads, under its own name -- the engine
/// layer has already chosen `~/Downloads/<name>`, and `<name> (1)` when that
/// is taken -- and the page is told where it went, or that it did not, to
/// say so beside the press. macOS never says where a finished one went, so
/// the place is kept from when it was asked for.
///
/// Anything else is refused: a page an agent sent runs in a frame on this
/// origin, and a `data:` or `blob:` link it clicks for itself is not the
/// reader asking for a file.
fn downloads(
    home: String,
) -> impl Fn(tauri::Webview<tauri::Wry>, tauri::webview::DownloadEvent<'_>) -> bool + Send + Sync + 'static
{
    use std::collections::HashMap;
    use std::sync::Mutex;
    use tauri::webview::DownloadEvent;
    let going: Mutex<HashMap<String, PathBuf>> = Mutex::default();
    move |w, event| match event {
        DownloadEvent::Requested { url, destination } => {
            if url.origin().ascii_serialization() != home {
                return false;
            }
            if let Ok(mut g) = going.lock() {
                g.insert(url.to_string(), destination.clone());
            }
            true
        }
        DownloadEvent::Finished { url, path, success } => {
            let kept = going.lock().ok().and_then(|mut g| g.remove(url.as_str()));
            let path = path.filter(|p| !p.as_os_str().is_empty()).or(kept);
            let detail = serde_json::json!({
                "ok": success,
                "path": path.map(|p| p.to_string_lossy().into_owned()),
            });
            let _ = w.eval(format!(
                "dispatchEvent(new CustomEvent('snyvi-downloaded',{{detail:{detail}}}))"
            ));
            true
        }
        _ => true,
    }
}

/// Hand a URL to whatever the desktop opens links with.
///
/// The same thing `snyvi`'s own `platform::open_url` does, written again here
/// because this binary links none of that crate -- which is the point of it
/// being separate. Failure is a line and nothing more: a link that would not
/// open is worth saying, and is never worth taking the window down for.
fn hand_to_desktop(url: &str) {
    use std::process::{Command, Stdio};
    #[cfg(windows)]
    {
        // `start` is a builtin of cmd, not a program, so this goes through the
        // shell -- and a command line for cmd has to be built rather than
        // passed as arguments. An unquoted `&` is where cmd stops reading a
        // URL and starts reading a second command, so the URL is written out
        // quoted, with any quote inside it dropped so it cannot close that
        // quoting and be read as one. The empty pair before it is the window
        // title, which `start` would otherwise take the URL for.
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let safe: String = url
            .chars()
            .filter(|c| *c != '"' && *c != '\n' && *c != '\r')
            .collect();
        if Command::new("cmd")
            .arg("/C")
            .raw_arg(format!("start \"\" \"{safe}\""))
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok()
        {
            return;
        }
    }
    #[cfg(not(windows))]
    for opener in ["xdg-open", "open"] {
        if Command::new(opener)
            .arg(url)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
        {
            return;
        }
    }
    eprintln!("snyvi-app: nothing on this desktop opens {url}");
}

/// The tray icon: how a hidden window is found again, and how snyvi is quit.
///
/// Two items, because there is nothing else a tray should decide. The library,
/// the daemon and everything about them belong to `snyvi` itself.
fn tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show snyvi", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit snyvi", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &PredefinedMenuItem::separator(app)?, &quit])?;

    let builder = TrayIconBuilder::with_id("snyvi")
        .icon(Image::from_bytes(TRAY_ICON)?)
        .tooltip("snyvi")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => reveal_all(app),
            "quit" => app.exit(0),
            _ => {}
        });

    // On Windows a left click should toggle the window and only a right click
    // open the menu, which is what people expect of a tray there. Linux's tray
    // protocol delivers no click events at all -- the menu is the whole
    // interface -- so there it has to answer both buttons.
    #[cfg(target_os = "windows")]
    let builder = {
        use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
        builder
            .show_menu_on_left_click(false)
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    let app = tray.app_handle();
                    if in_order(app)
                        .iter()
                        .any(|w| w.is_visible().unwrap_or(false))
                    {
                        hide_all(app);
                    } else {
                        reveal_all(app);
                    }
                }
            })
    };

    builder.build(app)?;
    Ok(())
}

/// Show a window that may be hidden, minimised, or simply behind something.
fn reveal(w: &WebviewWindow) {
    let _ = w.show();
    let _ = w.unminimize();
    let _ = w.set_focus();
}

/// The windows there are, the one used last at the end.
fn in_order(app: &AppHandle) -> Vec<WebviewWindow> {
    let Some(open) = app.try_state::<Open>() else {
        return Vec::new();
    };
    let list = held(&open.list).clone();
    list.all()
        .iter()
        .filter_map(|w| app.get_webview_window(&w.label))
        .collect()
}

/// Every window shown, the one used last in front of the others.
fn reveal_all(app: &AppHandle) {
    for w in in_order(app) {
        reveal(&w);
    }
}

fn hide_all(app: &AppHandle) {
    for w in in_order(app) {
        let _ = w.hide();
    }
}

/// What the shortcut does: with a window of snyvi's in front they all go
/// away, and otherwise -- hidden, minimised, behind the editor -- they all
/// come to the front. The same key both ways, so there is one thing to
/// remember.
fn toggle(app: &AppHandle) {
    let looking =
        |w: &WebviewWindow| w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false);
    if in_order(app).iter().any(looking) {
        hide_all(app);
    } else {
        reveal_all(app);
    }
}

/// The key to register, if any. `SNYVI_SHORTCUT` unset is the default key;
/// `0` (or `off`, `none`) is no key; anything else is read as a chord in the
/// usual `Ctrl+Shift+Space` spelling, with `CmdOrCtrl` for the key that is ⌘
/// on a Mac and Ctrl elsewhere.
///
/// On Linux the hotkey interface is X11's, so a Wayland session gets none --
/// rather than one that fires only when an X11 program has the focus, which
/// is worse than none. The desktop's own shortcut settings can bind a key to
/// `snyvi app` there, and that reaches the running window the same way.
fn shortcut_wanted() -> Option<String> {
    let key = match std::env::var("SNYVI_SHORTCUT") {
        Ok(v) => match v.trim() {
            "" | "0" | "off" | "none" | "no" | "false" => return None,
            k => k.to_string(),
        },
        Err(_) => SHORTCUT.to_string(),
    };
    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_none() {
        eprintln!(
            "snyvi-app: no global shortcut on Wayland; bind a key to `snyvi app` in the desktop's settings"
        );
        return None;
    }
    Some(key)
}

/// Whether the system's own window frame is wanted. `SNYVI_FRAME=1` (or
/// `yes`, `on`, `true`) says so, for a desktop whose title bars should all
/// look alike, or a window manager that draws its own; unset is the page's
/// frame, which is the default.
fn frame_wanted() -> bool {
    matches!(
        std::env::var("SNYVI_FRAME").as_deref().map(str::trim),
        Ok("1" | "yes" | "on" | "true")
    )
}

/// No daemon is known to be up: no URL was given, or a `snyvi://` link was
/// and nothing answers on the port. The `snyvi` beside this executable knows
/// how to start one -- `snyvi app` does, and runs this again with the URL,
/// the link's own if there was one -- so hand over to it. On unix that is an
/// exec, so the window that follows is this same process as far as whoever
/// launched it can tell.
/// The `snyvi` command beside this executable, when there is one. Beside it
/// rather than on PATH, so an install finds its own copy: the same rule the
/// daemon uses to find this binary, read the other way round.
fn snyvi_binary() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.canonicalize().ok())
        .and_then(|p| {
            p.parent()
                .map(|d| d.join(if cfg!(windows) { "snyvi.exe" } else { "snyvi" }))
        })
        .filter(|p| p.is_file())
}

fn hand_to_snyvi(link: Option<&str>) -> ! {
    if let Some(snyvi) = snyvi_binary() {
        let mut cmd = std::process::Command::new(&snyvi);
        cmd.arg("app");
        if let Some(l) = link {
            cmd.arg(l);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            let e = cmd.exec();
            eprintln!("snyvi-app: {}: {e}", snyvi.display());
        }
        // `snyvi.exe` is a console program, and one started from a window
        // with no console is given a new one -- a terminal that would sit
        // beside the viewer for as long as it is open. Nothing it prints here
        // is for anyone: the window that follows is the answer.
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        #[cfg(not(unix))]
        match cmd.status() {
            Ok(s) => std::process::exit(s.code().unwrap_or(1)),
            Err(e) => eprintln!("snyvi-app: {}: {e}", snyvi.display()),
        }
    }
    match link {
        Some(l) => eprintln!(
            "snyvi-app: {l}: no daemon on port {} and no snyvi beside this executable to start one; run `snyvi app` first",
            port()
        ),
        None => eprintln!("usage: snyvi-app <url>    (normally run for you by `snyvi app`)"),
    }
    std::process::exit(2);
}

/// Say once where the window went. Closing something and having it keep
/// running is worth one line the first time and nothing after that.
fn said_where_it_went() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        eprintln!(
            "snyvi-app: hidden to the tray. Click the tray icon to show it, or Quit from its menu."
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(link: &str) -> String {
        resolve(&link.parse().unwrap(), "http://127.0.0.1:7777").to_string()
    }

    fn goes(url: &str) -> bool {
        stays_home(&url.parse().unwrap(), "http://127.0.0.1:7777")
    }

    #[test]
    fn the_window_keeps_the_daemon_and_gives_the_web_away() {
        // Everything the viewer is made of stays.
        assert!(goes("http://127.0.0.1:7777/"));
        assert!(goes("http://127.0.0.1:7777/d/abc?window=1"));
        assert!(goes("http://127.0.0.1:7777/api/docs/abc/raw"));
        assert!(goes("about:blank"));
        // The web, and a port that is not the daemon's, do not.
        assert!(!goes("https://github.com/snymrova/snyvi"));
        assert!(!goes("http://127.0.0.1:7778/d/abc"));
        assert!(!goes("https://127.0.0.1:7777/d/abc"));
        assert!(!goes("mailto:a@b.c"));
        assert!(!goes("file:///etc/hosts"));
    }

    #[test]
    fn a_link_is_the_daemon_address_with_the_mark() {
        assert_eq!(
            r("snyvi://d/abc"),
            format!("http://127.0.0.1:7777/d/abc?{WINDOW_MARK}")
        );
        assert_eq!(
            r("snyvi:///d/abc"),
            format!("http://127.0.0.1:7777/d/abc?{WINDOW_MARK}")
        );
        assert_eq!(
            r("snyvi://"),
            format!("http://127.0.0.1:7777/?{WINDOW_MARK}")
        );
        assert_eq!(
            r("snyvi://d/abc?v=2"),
            format!("http://127.0.0.1:7777/d/abc?v=2&{WINDOW_MARK}")
        );
    }

    #[test]
    fn the_mark_carries_this_windows_version() {
        let v = env!("CARGO_PKG_VERSION");
        let s = |u: &str| stamped(u.parse().unwrap()).to_string();
        assert_eq!(
            s("http://127.0.0.1:7777/?window=1#cap=x"),
            format!("http://127.0.0.1:7777/?window={v}#cap=x")
        );
        assert_eq!(
            s("http://127.0.0.1:7777/d/abc?v=2&window=1"),
            format!("http://127.0.0.1:7777/d/abc?v=2&window={v}")
        );
        assert_eq!(
            s("http://127.0.0.1:7777/d/abc?v=2"),
            "http://127.0.0.1:7777/d/abc?v=2",
            "no mark, nothing added"
        );
    }

    /// #200: the state found on a GNOME box, 1920x1080 at 0,0, under a
    /// 29 px top bar. Mutter stacked it over the bar and the dock.
    #[test]
    fn a_window_as_big_as_its_monitor_goes_inside_the_work_area() {
        assert!(covers((1920, 1080), (1920, 1080)));
        assert!(covers((2000, 1100), (1920, 1080)));
        assert!(
            !covers((1920, 1051), (1920, 1080)),
            "the work area is not the monitor"
        );
        assert!(!covers((1280, 860), (1920, 1080)));
        assert!(!covers((1920, 1080), (0, 0)), "a monitor with no size");

        let area = (0, 29, 1920, 1051);
        let mut saved = serde_json::json!({ "width": 1920, "height": 1080, "x": 0, "y": 0, "prev_x": 0, "prev_y": 0,
            "maximized": true, "visible": true, "decorated": false, "fullscreen": false });
        assert_eq!(
            uncover(&mut saved, (1920, 1080), area),
            Some((320, 124, 1280, 860)),
            "its first-run size, in the middle of the work area"
        );
        assert_eq!(
            (saved["x"].as_i64(), saved["y"].as_i64()),
            (Some(320), Some(124))
        );
        assert_eq!(
            (saved["prev_x"].as_i64(), saved["prev_y"].as_i64()),
            (Some(320), Some(124))
        );
        assert_eq!(
            (saved["width"].as_u64(), saved["height"].as_u64()),
            (Some(1280), Some(860))
        );
        assert_eq!(
            saved["maximized"], true,
            "maximised stays as the reader left it"
        );
        assert!(
            uncover(&mut saved, (1920, 1080), area).is_none(),
            "once is enough"
        );
        // A monitor with no panel: its work area is all of it, and the
        // window still comes back smaller than it.
        let mut side =
            serde_json::json!({ "width": 1920, "height": 1080, "x": 0, "y": 0, "maximized": true });
        assert_eq!(
            uncover(&mut side, (1920, 1080), (0, 0, 1920, 1080)),
            Some((320, 110, 1280, 860))
        );

        let mut fine = serde_json::json!({ "width": 1280, "height": 860, "x": 300, "y": 120 });
        let before = fine.clone();
        assert!(uncover(&mut fine, (1920, 1080), area).is_none());
        assert_eq!(fine, before, "a window that fits is left where it is");
    }
}
