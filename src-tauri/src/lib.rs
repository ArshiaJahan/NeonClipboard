//! NEONCLIPBOARD — the last 5 things you copied, one click away.
mod history;
mod neondock;

use clipboard_rs::{ClipboardContext, ClipboardHandler, ClipboardWatcher, ClipboardWatcherContext};
use history::Item;
use neondock::{Edge, Kind};
use serde::{Deserialize, Serialize};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

const SIDE_W: f64 = 360.0;
const SIDE_H: f64 = 770.0;
const ROW_W: f64 = 1260.0;
const ROW_H: f64 = 236.0;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    /// right | left | top | bottom | float
    pub anchor: String,
    pub pinned: bool,
    pub autostart: bool,
    pub persist: bool,
    pub float_pos: Option<(i32, i32)>,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { anchor: "right".into(), pinned: false, autostart: true, persist: true, float_pos: None }
    }
}

struct State {
    items: Vec<Item>,
    settings: Settings,
    hidden_at: u64,
}
fn st() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(State { items: vec![], settings: Settings::default(), hidden_at: 0 }))
}

fn settings_path() -> std::path::PathBuf {
    history::data_dir().join("settings.json")
}
fn save_settings(s: &Settings) {
    let _ = std::fs::create_dir_all(history::data_dir());
    let _ = std::fs::write(settings_path(), serde_json::to_string_pretty(s).unwrap_or_default());
}

fn edge_of(anchor: &str) -> Option<Edge> {
    match anchor {
        "right" => Some(Edge::Right),
        "left" => Some(Edge::Left),
        "top" => Some(Edge::Top),
        "bottom" => Some(Edge::Bottom),
        _ => None,
    }
}

/// Size and place the window for its anchor, next to any other docked Neon panels.
fn place(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    let s = st().lock().unwrap().settings.clone();
    let edge = edge_of(&s.anchor);
    neondock::set_mode(if edge.is_some() { Kind::Edge } else { Kind::Float }, edge, !s.pinned);
    let Some(m) = w.current_monitor().ok().flatten().or_else(|| w.primary_monitor().ok().flatten()) else { return };
    let sc = m.scale_factor();
    let mon = [m.position().x, m.position().y, m.size().width as i32, m.size().height as i32];
    let wa = m.work_area();
    let (wx, wy, ww, wh) = (wa.position.x, wa.position.y, wa.size.width as i32, wa.size.height as i32);
    let work = [wx, wy, ww, wh];
    let side = (((SIDE_W * sc) as i32), ((SIDE_H * sc) as i32).min(wh - (24.0 * sc) as i32));
    let row = ((ROW_W * sc) as i32).min(ww - (24.0 * sc) as i32);
    let rh = (ROW_H * sc) as i32;
    let (rect, horizontal) = match edge {
        Some(Edge::Right) => ([wx + ww - neondock::offset(Edge::Right, mon, work) - side.0, wy + (wh - side.1) / 2, side.0, side.1], false),
        Some(Edge::Left) => ([wx + neondock::offset(Edge::Left, mon, work), wy + (wh - side.1) / 2, side.0, side.1], false),
        Some(Edge::Top) => ([wx + (ww - row) / 2, wy + neondock::offset(Edge::Top, mon, work), row, rh], true),
        Some(Edge::Bottom) => ([wx + (ww - row) / 2, wy + wh - neondock::offset(Edge::Bottom, mon, work) - rh, row, rh], true),
        Some(Edge::Corner) | None => {
            let (x, y) = s.float_pos.unwrap_or((wx + ww - side.0 - (80.0 * sc) as i32, wy + (wh - side.1) / 2));
            ([x, y, side.0, side.1], false)
        }
    };
    neondock::put(&w, rect, work);
    let _ = app.emit("layout", horizontal);
}

/// Live command from NEONTOOLS' Arrange tab: `{"anchor": "right"|"left"|"top"|"bottom"|"float"}`.
/// NeonDock re-places the window afterwards (when it's showing).
fn dock_command(app: &AppHandle, set: &serde_json::Value) {
    let Some(a) = set["anchor"].as_str() else { return };
    if !["right", "left", "top", "bottom", "float"].contains(&a) {
        return;
    }
    let settings = {
        let mut g = st().lock().unwrap();
        g.settings.anchor = a.to_string();
        g.settings.clone()
    };
    save_settings(&settings);
    let edge = edge_of(a);
    neondock::set_mode(if edge.is_some() { Kind::Edge } else { Kind::Float }, edge, !settings.pinned);
    let _ = app.emit("settings", &settings);
}

fn show(app: &AppHandle) {
    place(app);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
        let _ = app.emit("shown", ());
    }
}

fn hide(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if st().lock().unwrap().settings.anchor == "float" {
            if let Ok(p) = w.outer_position() {
                let mut g = st().lock().unwrap();
                g.settings.float_pos = Some((p.x, p.y));
                save_settings(&g.settings);
            }
        }
        let _ = w.hide();
        st().lock().unwrap().hidden_at = history::now();
    }
}

fn toggle(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    let just_hidden = history::now().saturating_sub(st().lock().unwrap().hidden_at) < 400;
    if w.is_visible().unwrap_or(false) {
        hide(app);
    } else if !just_hidden {
        show(app);
    }
}

fn changed(app: &AppHandle) {
    let (items, persist) = {
        let g = st().lock().unwrap();
        (g.items.clone(), g.settings.persist)
    };
    history::save(&items, persist);
    let _ = app.emit("history", &items);
}

struct Watch(AppHandle);
impl ClipboardHandler for Watch {
    fn on_clipboard_change(&mut self) {
        std::thread::sleep(Duration::from_millis(60));
        let Ok(ctx) = ClipboardContext::new() else { return };
        if let Some(it) = history::capture(&ctx) {
            let added = history::push(&mut st().lock().unwrap().items, it);
            if added {
                changed(&self.0);
            }
        }
    }
}

// ───────────── commands ─────────────

#[derive(Serialize)]
struct Boot {
    items: Vec<Item>,
    settings: Settings,
    platform: &'static str,
    version: &'static str,
}

#[tauri::command(async)]
fn boot() -> Boot {
    let g = st().lock().unwrap();
    Boot { items: g.items.clone(), settings: g.settings.clone(), platform: if cfg!(windows) { "windows" } else { "macos" }, version: env!("CARGO_PKG_VERSION") }
}

#[tauri::command(async)]
fn copy_item(id: String) -> Result<(), String> {
    let it = st().lock().unwrap().items.iter().find(|i| i.id == id).cloned().ok_or("That item is gone")?;
    let ctx = ClipboardContext::new().map_err(|e| e.to_string())?;
    history::restore(&ctx, &it)
}

#[tauri::command(async)]
fn delete_item(app: AppHandle, id: String) {
    let removed = {
        let mut g = st().lock().unwrap();
        let before = g.items.len();
        g.items.retain(|i| i.id != id);
        before != g.items.len()
    };
    if removed {
        changed(&app);
    }
}

#[tauri::command(async)]
fn clear_history(app: AppHandle) {
    st().lock().unwrap().items.clear();
    changed(&app);
}

#[tauri::command(async)]
fn set_settings(app: AppHandle, settings: Settings) {
    let old = st().lock().unwrap().settings.clone();
    st().lock().unwrap().settings = settings.clone();
    save_settings(&settings);
    if old.persist != settings.persist {
        changed(&app);
    }
    if old.autostart != settings.autostart {
        apply_autostart(&app, settings.autostart);
    }
    if old.anchor != settings.anchor || old.pinned != settings.pinned {
        place(&app);
    }
    let _ = app.emit("settings", &settings);
}

#[tauri::command(async)]
fn hide_window(app: AppHandle) {
    hide(&app);
}

#[tauri::command(async)]
fn quit(app: AppHandle) {
    neondock::shutdown();
    app.exit(0);
}

fn apply_autostart(app: &AppHandle, on: bool) {
    if std::env::var_os("NEONCLIP_NO_AUTOSTART").is_some() {
        return;
    }
    let al = app.autolaunch();
    if al.is_enabled().unwrap_or(false) != on {
        let _ = if on { al.enable() } else { al.disable() };
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Show clipboard history", true, None::<&str>)?;
    let clear = MenuItem::with_id(app, "clear", "Clear history", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &clear, &sep, &quit_i])?;
    let mut b = TrayIconBuilder::with_id("main")
        .tooltip("NEONCLIPBOARD · last 5 copies")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "open" => show(app),
            "clear" => clear_history(app.clone()),
            "quit" => {
                neondock::shutdown();
                app.exit(0)
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                toggle(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let first_run = !settings_path().exists();
    {
        let mut g = st().lock().unwrap();
        g.settings = std::fs::read_to_string(settings_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        g.items = if g.settings.persist { history::load() } else { vec![] };
        g.items.retain(|i| i.kind != "image" || history::image_path(&i.id).exists());
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--autostart"])))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            let h = app.handle().clone();
            let _ = build_tray(&h);
            let sc = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyV);
            let _ = h.global_shortcut().on_shortcut(sc, |app, _, ev| {
                if ev.state == ShortcutState::Pressed {
                    let a = app.clone();
                    std::thread::spawn(move || toggle(&a));
                }
            });
            if first_run {
                save_settings(&st().lock().unwrap().settings);
                apply_autostart(&h, true);
            }
            let s = st().lock().unwrap().settings.clone();
            let edge = edge_of(&s.anchor);
            neondock::start(&h, "neonclipboard", "main", if edge.is_some() { Kind::Edge } else { Kind::Float }, edge, Some(|app: &AppHandle| {
                if app.get_webview_window("main").and_then(|w| w.is_visible().ok()).unwrap_or(false) {
                    place(app);
                }
            }));
            neondock::on_command(dock_command);
            if let Some(w) = app.get_webview_window("main") {
                let a = h.clone();
                w.on_window_event(move |ev| {
                    if let WindowEvent::Focused(false) = ev {
                        let a = a.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(160));
                            let pinned = st().lock().unwrap().settings.pinned;
                            let focused = a.get_webview_window("main").and_then(|w| w.is_focused().ok()).unwrap_or(true);
                            if !pinned && !focused && std::env::var("NEONCLIP_TEST").is_err() {
                                hide(&a);
                            }
                        });
                    }
                });
            }
            // watch the clipboard
            let wh = h.clone();
            std::thread::spawn(move || {
                if let Ok(mut w) = ClipboardWatcherContext::new() {
                    w.add_handler(Watch(wh));
                    w.start_watch();
                }
            });
            place(&h);
            // started at login: stay in the tray. Started by hand: show once so you see it.
            if !std::env::args().any(|a| a == "--autostart") {
                show(&h);
            }
            if std::env::var("NEONCLIP_TEST").as_deref() == Ok("smoke") {
                smoke(h.clone());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![boot, copy_item, delete_item, clear_history, set_settings, hide_window, quit])
        .run(tauri::generate_context!())
        .expect("error while running NEONCLIPBOARD");
}

/// Dev aid (NEONCLIP_TEST=smoke, NEONCLIP_DATA=<temp>, NEONCLIP_NO_AUTOSTART=1): copies text, an
/// image and files, checks the history, copies an old item back, cycles the anchors, then restores
/// whatever text was on the clipboard before.
fn smoke(app: AppHandle) {
    use clipboard_rs::Clipboard;
    std::thread::spawn(move || {
        let ok_all = std::sync::atomic::AtomicBool::new(true);
        let check = |name: &str, pass: bool| {
            if !pass {
                ok_all.store(false, std::sync::atomic::Ordering::SeqCst);
            }
            println!("SMOKE {} {name}", if pass { "PASS" } else { "FAIL" });
        };
        let ctx = ClipboardContext::new().expect("clipboard");
        let before = ctx.get_text().ok();
        let wait = || std::thread::sleep(Duration::from_millis(700));
        std::thread::sleep(Duration::from_secs(2));
        clear_history(app.clone());
        ctx.set_text("NEON smoke · first line\nsecond line".into()).unwrap();
        wait();
        ctx.set_text("https://github.com/ArshiaJahan".into()).unwrap();
        wait();
        let img = image::DynamicImage::ImageRgb8(image::ImageBuffer::from_fn(160, 90, |x, y| image::Rgb([0, (x * 255 / 160) as u8, (y * 255 / 90) as u8])));
        {
            use clipboard_rs::common::RustImage;
            ctx.set_image(clipboard_rs::RustImageData::from_dynamic_image(img)).unwrap();
        }
        wait();
        let tmp = std::env::temp_dir().join("neonclip_smoke.txt");
        let _ = std::fs::write(&tmp, "smoke");
        let _ = ctx.set_files(vec![tmp.to_string_lossy().to_string()]);
        wait();
        let items = st().lock().unwrap().items.clone();
        let kinds: Vec<&str> = items.iter().map(|i| i.kind.as_str()).collect();
        println!("SMOKE kinds {kinds:?}");
        check("captures text, image and files, newest first", kinds == ["files", "image", "text", "text"]);
        check("image thumbnail", items.get(1).map(|i| i.thumb.starts_with("data:image/png") && i.w == 160).unwrap_or(false));
        // copy the oldest back: it must move to the top
        let oldest = items.last().map(|i| i.id.clone()).unwrap_or_default();
        check("copy back", copy_item(oldest.clone()).is_ok());
        wait();
        let top = st().lock().unwrap().items.first().map(|i| i.id.clone());
        check("copied item moves to top", top.as_deref() == Some(oldest.as_str()));
        check("no duplicate", st().lock().unwrap().items.len() == 4);
        check("clipboard holds it", ctx.get_text().map(|t| t.starts_with("NEON smoke")).unwrap_or(false));
        check("history saved", history::load().len() == 4);
        for a in ["right", "top", "float", "right"] {
            let mut s = st().lock().unwrap().settings.clone();
            s.anchor = a.into();
            s.pinned = true;
            set_settings(app.clone(), s);
            show(&app);
            std::thread::sleep(Duration::from_millis(1200));
            println!("SMOKE stage {a}");
            std::thread::sleep(Duration::from_millis(1500));
        }
        if let Some(t) = before {
            let _ = ctx.set_text(t);
        }
        let _ = std::fs::remove_file(tmp);
        let ok = ok_all.load(std::sync::atomic::Ordering::SeqCst);
        println!("SMOKE done {}", if ok { "PASS" } else { "FAIL" });
        neondock::shutdown();
        app.exit(if ok { 0 } else { 1 });
    });
}
