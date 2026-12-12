//! TekNote desktop shell: commands, sticky windows, tray, global hotkey, watcher.
use base64::Engine;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use teknote_core::import_md::{import_markdown_folder, MdImportOptions};
use teknote_core::import_plum::{self, PlumOptions};
use teknote_core::model::*;
use teknote_core::settings::Settings;
use teknote_core::vault::SyncStats;
use teknote_core::watcher::VaultWatcher;
use teknote_core::{ListScope, Vault};

type CmdResult<T> = Result<T, String>;

struct AppState {
    vault: Mutex<Option<Vault>>,
    watcher: Mutex<Option<VaultWatcher>>,
    settings: Mutex<Settings>,
    settings_path: PathBuf,
    local_base: PathBuf,
    hotkey_error: Mutex<Option<String>>,
}

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn with_vault<T>(st: &State<AppState>, f: impl FnOnce(&mut Vault) -> teknote_core::Result<T>) -> CmdResult<T> {
    let mut g = st.vault.lock().map_err(err)?;
    let v = g.as_mut().ok_or("No vault is open yet.")?;
    f(v).map_err(err)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    version: String,
    platform: String,
    vault_path: Option<String>,
    vault_name: Option<String>,
    default_vault_path: String,
    hotkey_error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VaultInfo {
    path: String,
    name: String,
    id: String,
    rebuilt: bool,
    pages: usize,
}

fn default_vault_path(app: &AppHandle) -> PathBuf {
    app.path()
        .document_dir()
        .or_else(|_| app.path().home_dir())
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("TekNote Vault")
}

#[tauri::command]
fn app_info(app: AppHandle, st: State<AppState>) -> CmdResult<AppInfo> {
    let g = st.vault.lock().map_err(err)?;
    Ok(AppInfo {
        version: teknote_core::VERSION.into(),
        platform: std::env::consts::OS.into(),
        vault_path: g.as_ref().map(|v| v.root.display().to_string()),
        vault_name: g.as_ref().map(|v| v.meta.name.clone()),
        default_vault_path: default_vault_path(&app).display().to_string(),
        hotkey_error: st.hotkey_error.lock().map_err(err)?.clone(),
    })
}

#[tauri::command]
fn get_settings(st: State<AppState>) -> CmdResult<Settings> {
    Ok(st.settings.lock().map_err(err)?.clone())
}

#[tauri::command]
fn set_settings(app: AppHandle, st: State<AppState>, settings: Settings) -> CmdResult<Option<String>> {
    let old_hotkey = st.settings.lock().map_err(err)?.hotkey.clone();
    settings.save(&st.settings_path).map_err(err)?;
    *st.settings.lock().map_err(err)? = settings.clone();
    if old_hotkey != settings.hotkey {
        let _ = app.global_shortcut().unregister_all();
        register_hotkey(&app, &settings.hotkey);
    }
    Ok(st.hotkey_error.lock().map_err(err)?.clone())
}

fn start_watcher(app: &AppHandle, v: &Vault) -> Option<VaultWatcher> {
    let mut roots = vec![v.root.clone()];
    roots.extend(v.meta.linked_folders.iter().map(|l| PathBuf::from(&l.path)));
    let handle = app.clone();
    teknote_core::watcher::watch(&roots, std::time::Duration::from_millis(300), move |_paths| {
        let st = handle.state::<AppState>();
        let stats: Option<SyncStats> = st.vault.lock().ok().and_then(|mut g| g.as_mut().and_then(|v| v.sync_index().ok()));
        if let Some(s) = stats {
            if !s.changed.is_empty() || !s.removed.is_empty() {
                let _ = handle.emit("vault-changed", s);
            }
        }
    })
    .ok()
}

fn do_open_vault(app: &AppHandle, st: &State<AppState>, path: &Path, create: bool) -> CmdResult<VaultInfo> {
    let v = if create { Vault::create(path, &st.local_base) } else { Vault::open(path, &st.local_base) }.map_err(err)?;
    let _ = app.asset_protocol_scope().allow_directory(&v.root, true);
    for l in &v.meta.linked_folders {
        let _ = app.asset_protocol_scope().allow_directory(&l.path, true);
    }
    let info = VaultInfo {
        path: v.root.display().to_string(),
        name: v.meta.name.clone(),
        id: v.meta.vault_id.clone(),
        rebuilt: v.rebuilt_on_open,
        pages: v.list(&ListScope::All).len(),
    };
    *st.watcher.lock().map_err(err)? = start_watcher(app, &v);
    *st.vault.lock().map_err(err)? = Some(v);
    {
        let mut s = st.settings.lock().map_err(err)?;
        s.vault_path = Some(info.path.clone());
        s.save(&st.settings_path).map_err(err)?;
    }
    Ok(info)
}

#[tauri::command]
fn open_vault(app: AppHandle, st: State<AppState>, path: String, create: bool) -> CmdResult<VaultInfo> {
    let info = do_open_vault(&app, &st, Path::new(&path), create)?;
    reopen_stickies(&app);
    Ok(info)
}

#[tauri::command]
fn tree(st: State<AppState>) -> CmdResult<Tree> {
    with_vault(&st, |v| Ok(v.tree()))
}

#[tauri::command]
fn list_pages(st: State<AppState>, scope: ListScope) -> CmdResult<Vec<PageSummary>> {
    with_vault(&st, |v| Ok(v.list(&scope)))
}

#[tauri::command]
fn read_page(st: State<AppState>, id: String) -> CmdResult<PageFull> {
    with_vault(&st, |v| v.read_page(&id))
}

#[tauri::command]
fn page_dir(st: State<AppState>, id: String) -> CmdResult<String> {
    with_vault(&st, |v| {
        let rel = v.index.path_of(&id).ok_or_else(|| teknote_core::Error::NotFound(id.clone()))?;
        Ok(v.abs_path(&rel).parent().map(|p| p.display().to_string()).unwrap_or_default())
    })
}

#[tauri::command]
fn create_page(st: State<AppState>, page: NewPage) -> CmdResult<PageFull> {
    with_vault(&st, |v| v.create_page(&page))
}

#[tauri::command]
fn save_page(st: State<AppState>, req: SaveRequest) -> CmdResult<SaveOutcome> {
    with_vault(&st, |v| v.save_page(&req))
}

#[tauri::command]
fn create_notebook(st: State<AppState>, name: String) -> CmdResult<String> {
    with_vault(&st, |v| v.create_notebook(&name))
}

#[tauri::command]
fn create_section(st: State<AppState>, notebook: String, name: String) -> CmdResult<String> {
    with_vault(&st, |v| v.create_section(&notebook, &name))
}

#[tauri::command]
fn trash_page(app: AppHandle, st: State<AppState>, id: String) -> CmdResult<TrashEntry> {
    let e = with_vault(&st, |v| v.trash_page(&id))?;
    if let Some(w) = app.get_webview_window(&sticky_label(&id)) {
        let _ = w.close();
    }
    Ok(e)
}

#[tauri::command]
fn list_trash(st: State<AppState>) -> CmdResult<Vec<TrashEntry>> {
    with_vault(&st, |v| Ok(v.list_trash()))
}

#[tauri::command]
fn restore_trash(st: State<AppState>, trash_id: String) -> CmdResult<String> {
    with_vault(&st, |v| v.restore_trash(&trash_id))
}

#[tauri::command]
fn empty_trash(st: State<AppState>) -> CmdResult<usize> {
    with_vault(&st, |v| v.purge_trash(0))
}

#[tauri::command]
fn search(st: State<AppState>, query: String, limit: Option<usize>) -> CmdResult<Vec<PageSummary>> {
    with_vault(&st, |v| v.search(&query, limit.unwrap_or(200)))
}

#[tauri::command]
fn saved_searches(st: State<AppState>) -> CmdResult<Vec<SavedSearch>> {
    with_vault(&st, |v| Ok(v.saved_searches()))
}

#[tauri::command]
fn save_search(st: State<AppState>, name: String, query: String) -> CmdResult<SavedSearch> {
    with_vault(&st, |v| v.save_search(&name, &query))
}

#[tauri::command]
fn delete_search(st: State<AppState>, id: String) -> CmdResult<()> {
    with_vault(&st, |v| v.delete_search(&id))
}

#[tauri::command]
fn tags(st: State<AppState>) -> CmdResult<Vec<TagCount>> {
    with_vault(&st, |v| Ok(v.tags()))
}

#[tauri::command]
fn conflicts(st: State<AppState>) -> CmdResult<Vec<ConflictInfo>> {
    with_vault(&st, |v| Ok(v.conflicts()))
}

#[tauri::command]
fn rebuild_index(st: State<AppState>) -> CmdResult<SyncStats> {
    with_vault(&st, |v| v.rebuild_index())
}

#[tauri::command]
fn resolve_link(st: State<AppState>, target: String) -> CmdResult<Option<String>> {
    with_vault(&st, |v| Ok(v.resolve_link(&target)))
}

#[tauri::command]
fn save_attachment(st: State<AppState>, page_id: String, file_name: String, data_base64: String) -> CmdResult<String> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(data_base64.as_bytes()).map_err(err)?;
    if bytes.len() > 200 * 1024 * 1024 {
        return Err("Attachments are limited to 200 MB in v0.1.".into());
    }
    with_vault(&st, |v| v.save_attachment(&page_id, &file_name, &bytes))
}

/// Copy a file chosen in the file picker into the page's attachments folder.
#[tauri::command]
fn attach_path(st: State<AppState>, page_id: String, path: String) -> CmdResult<String> {
    let p = Path::new(&path);
    let meta = std::fs::metadata(p).map_err(err)?;
    if meta.len() > 200 * 1024 * 1024 {
        return Err("Attachments are limited to 200 MB in v0.1.".into());
    }
    let bytes = std::fs::read(p).map_err(err)?;
    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "file".into());
    with_vault(&st, |v| v.save_attachment(&page_id, &name, &bytes))
}

#[tauri::command]
fn import_markdown(app: AppHandle, st: State<AppState>, path: String, options: MdImportOptions) -> CmdResult<ImportReport> {
    let rep = with_vault(&st, |v| import_markdown_folder(v, Path::new(&path), &options))?;
    // A linked folder needs a watcher and image access too.
    let g = st.vault.lock().map_err(err)?;
    if let Some(v) = g.as_ref() {
        for l in &v.meta.linked_folders {
            let _ = app.asset_protocol_scope().allow_directory(&l.path, true);
        }
        *st.watcher.lock().map_err(err)? = start_watcher(&app, v);
    }
    Ok(rep)
}

#[tauri::command]
fn default_plum_path() -> Option<String> {
    import_plum::default_local_state().filter(|p| p.join("plum.sqlite").is_file()).map(|p| p.display().to_string())
}

#[tauri::command]
fn import_plum_db(st: State<AppState>, path: String, include_deleted: bool) -> CmdResult<ImportReport> {
    with_vault(&st, |v| import_plum::import_plum(v, Path::new(&path), &PlumOptions { include_deleted }))
}

// ---------- stickies ----------

fn sticky_label(id: &str) -> String {
    format!("sticky-{}", id.to_lowercase())
}

fn open_sticky_window(app: &AppHandle, w: &StickyWindow) -> tauri::Result<()> {
    let label = sticky_label(&w.id);
    if let Some(win) = app.get_webview_window(&label) {
        win.show()?;
        win.set_focus()?;
        return Ok(());
    }
    let url = WebviewUrl::App(format!("index.html#/sticky/{}", w.id).into());
    let height = if w.collapsed { 44.0 } else { w.height };
    let mut b = WebviewWindowBuilder::new(app, &label, url)
        .title("TekNote sticky")
        .decorations(false)
        .always_on_top(w.on_top)
        .skip_taskbar(true)
        .resizable(true)
        .min_inner_size(180.0, 44.0)
        .inner_size(w.width, height);
    match (w.x, w.y) {
        (Some(x), Some(y)) => b = b.position(x, y),
        _ => {
            // New sticky: open on the monitor under the mouse, near the cursor.
            if let Ok(pos) = app.cursor_position() {
                let scale = app
                    .monitor_from_point(pos.x, pos.y)
                    .ok()
                    .flatten()
                    .map(|m| m.scale_factor())
                    .unwrap_or(1.0);
                b = b.position(pos.x / scale - 40.0, pos.y / scale - 20.0);
            } else {
                b = b.center();
            }
        }
    }
    let win = b.build()?;
    ember_border(&win);
    let _ = win.set_focus();
    Ok(())
}

/// Windows 11 paints a 1px border around our frameless windows in the system accent colour
/// (green on some PCs). Paint it a warm Ember brown instead. Older Windows ignores this.
#[cfg(target_os = "windows")]
fn ember_border(win: &tauri::WebviewWindow) {
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_BORDER_COLOR};
    // COLORREF is 0x00BBGGRR: this is #3D2418, a dark Ember brown.
    const EMBER_BORDER: u32 = 0x0018_243D;
    if let Ok(h) = win.hwnd() {
        unsafe {
            DwmSetWindowAttribute(h.0 as _, DWMWA_BORDER_COLOR as _, &EMBER_BORDER as *const u32 as _, 4);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn ember_border(_win: &tauri::WebviewWindow) {}

fn reopen_stickies(app: &AppHandle) {
    let st = app.state::<AppState>();
    if !st.settings.lock().map(|s| s.reopen_stickies).unwrap_or(true) {
        return;
    }
    let wins: Vec<StickyWindow> = st.vault.lock().ok().and_then(|g| g.as_ref().map(|v| v.sticky_windows())).unwrap_or_default();
    for w in wins.into_iter().filter(|w| w.open) {
        let _ = open_sticky_window(app, &w);
    }
}

fn new_sticky_internal(app: &AppHandle, color: Option<String>) -> CmdResult<PageFull> {
    let st = app.state::<AppState>();
    let (page, win) = {
        let mut g = st.vault.lock().map_err(err)?;
        let v = g.as_mut().ok_or("Open a vault first.")?;
        let p = v.create_sticky(color.as_deref(), "").map_err(err)?;
        let w = v.sticky_windows().into_iter().find(|w| w.id == p.summary.id).unwrap_or_else(|| StickyWindow::new(&p.summary.id));
        (p, w)
    };
    open_sticky_window(app, &win).map_err(err)?;
    let _ = app.emit("vault-changed", ());
    Ok(page)
}

#[tauri::command]
fn new_sticky(app: AppHandle, color: Option<String>) -> CmdResult<PageFull> {
    new_sticky_internal(&app, color)
}

#[tauri::command]
fn open_sticky(app: AppHandle, st: State<AppState>, id: String) -> CmdResult<()> {
    let mut w = with_vault(&st, |v| Ok(v.sticky_windows().into_iter().find(|w| w.id == id)))?.unwrap_or_else(|| StickyWindow::new(&id));
    w.open = true;
    with_vault(&st, |v| v.set_sticky_window(&w))?;
    open_sticky_window(&app, &w).map_err(err)
}

#[tauri::command]
fn sticky_windows(st: State<AppState>) -> CmdResult<Vec<StickyWindow>> {
    with_vault(&st, |v| Ok(v.sticky_windows()))
}

#[tauri::command]
fn set_sticky_window(app: AppHandle, st: State<AppState>, window: StickyWindow) -> CmdResult<()> {
    with_vault(&st, |v| v.set_sticky_window(&window))?;
    if let Some(win) = app.get_webview_window(&sticky_label(&window.id)) {
        let _ = win.set_always_on_top(window.on_top);
        if !window.open {
            let _ = win.close();
        }
    }
    Ok(())
}

#[tauri::command]
fn promote_sticky(app: AppHandle, st: State<AppState>, id: String, notebook: String, section: Option<String>) -> CmdResult<PageFull> {
    let p = with_vault(&st, |v| v.promote_sticky(&id, &notebook, section.as_deref()))?;
    if let Some(w) = app.get_webview_window(&sticky_label(&id)) {
        let _ = w.close();
    }
    let _ = app.emit("vault-changed", ());
    Ok(p)
}

#[tauri::command]
fn demote_to_sticky(app: AppHandle, st: State<AppState>, id: String) -> CmdResult<PageFull> {
    let p = with_vault(&st, |v| v.demote_to_sticky(&id))?;
    let w = StickyWindow::new(&id);
    open_sticky_window(&app, &w).map_err(err)?;
    Ok(p)
}

#[tauri::command]
fn show_main(app: AppHandle, page_id: Option<String>) -> CmdResult<()> {
    show_main_window(&app);
    if let Some(id) = page_id {
        let _ = app.emit_to("main", "open-page", id);
    }
    Ok(())
}

fn show_main_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn register_hotkey(app: &AppHandle, hotkey: &str) {
    let st = app.state::<AppState>();
    let res = app.global_shortcut().on_shortcut(hotkey, |app, _sc, ev| {
        if ev.state() == ShortcutState::Pressed {
            let _ = new_sticky_internal(app, None);
        }
    });
    let msg = res.err().map(|e| format!("Could not register {hotkey}: {e}. Another app may use it; pick a different one in Settings."));
    if let Ok(mut g) = st.hotkey_error.lock() {
        *g = msg;
    };
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let new = MenuItem::with_id(app, "new", "New sticky", true, None::<&str>)?;
    let show = MenuItem::with_id(app, "show", "Open TekNote", true, None::<&str>)?;
    let all = MenuItem::with_id(app, "stickies", "Show all stickies", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit TekNote", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&new, &show, &all, &sep, &quit])?;
    let mut b = TrayIconBuilder::with_id("teknote")
        .tooltip("TekNote")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "new" => {
                let _ = new_sticky_internal(app, None);
            }
            "show" => show_main_window(app),
            "stickies" => {
                let st = app.state::<AppState>();
                let wins: Vec<StickyWindow> = st.vault.lock().ok().and_then(|g| g.as_ref().map(|v| v.sticky_windows())).unwrap_or_default();
                for mut w in wins {
                    w.open = true;
                    let _ = open_sticky_window(app, &w);
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let tauri::tray::TrayIconEvent::DoubleClick { .. } = ev {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.build(app)?;
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main_window(app)))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let local_base = app.path().local_data_dir().unwrap_or_else(|_| std::env::temp_dir()).join("TekNote");
            std::fs::create_dir_all(&local_base)?;
            let settings_path = local_base.join("settings.json");
            let settings = Settings::load(&settings_path);
            app.manage(AppState {
                vault: Mutex::new(None),
                watcher: Mutex::new(None),
                settings: Mutex::new(settings.clone()),
                settings_path,
                local_base,
                hotkey_error: Mutex::new(None),
            });
            let handle = app.handle().clone();
            if let Some(p) = settings.vault_path.as_deref() {
                if teknote_core::vault::is_vault(Path::new(p)) {
                    let st = handle.state::<AppState>();
                    let _ = do_open_vault(&handle, &st, Path::new(p), false);
                    reopen_stickies(&handle);
                }
            }
            if let Some(main) = handle.get_webview_window("main") {
                ember_border(&main);
            }
            register_hotkey(&handle, &settings.hotkey);
            build_tray(&handle)?;
            Ok(())
        })
        .on_window_event(|win, ev| {
            // Closing the main window hides it to the tray so stickies and the hotkey keep working.
            if win.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = ev {
                    api.prevent_close();
                    let _ = win.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            app_info, get_settings, set_settings, open_vault, tree, list_pages, read_page, page_dir, create_page, save_page,
            create_notebook, create_section, trash_page, list_trash, restore_trash, empty_trash, search, saved_searches,
            save_search, delete_search, tags, conflicts, rebuild_index, resolve_link, save_attachment, attach_path, import_markdown,
            default_plum_path, import_plum_db, new_sticky, open_sticky, sticky_windows, set_sticky_window, promote_sticky,
            demote_to_sticky, show_main
        ])
        .run(tauri::generate_context!())
        .expect("error while running TekNote");
}
