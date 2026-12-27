//! The Mac app's own menus: App › Settings… ⌘, and File › New chat ⌘N, beside the usual Edit, View and
//! Window menus. A pick is passed to the page as a `gtm:menu` event; the screens do the rest (frame.tsx).
//! In the person's language: the page says which (`gtmDesktop.setLang`, bridge.rs) and the menus are built again with
//! the app's own catalogs (gtm_core::i18n). Help › Send diagnostics… makes a zip of the recent logs, secrets scrubbed,
//! and shows it in Finder (`recover::diagnostics`); nothing is uploaded.
use gtm_core::i18n::tr;
use tauri::menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::{AppHandle, Manager};

fn build(app: &AppHandle, lang: &str) -> tauri::Result<()> {
    let t = |s: &str| tr(lang, s, &[]);
    let name = app.package_info().name.clone();
    let ta = |s: &str| tr(lang, s, &[("app", &name)]);
    let settings = MenuItemBuilder::with_id("settings", t("Settings…"))
        .accelerator("CmdOrCtrl+,")
        .build(app)?;
    let new_chat = MenuItemBuilder::with_id("new-chat", t("New chat"))
        .accelerator("CmdOrCtrl+N")
        .build(app)?;
    let app_menu = SubmenuBuilder::new(app, &name)
        .about_with_text(ta("About {app}"), None)
        .separator()
        .item(&settings)
        .separator()
        .services_with_text(t("Services"))
        .separator()
        .hide_with_text(ta("Hide {app}"))
        .hide_others_with_text(t("Hide Others"))
        .show_all_with_text(t("Show All"))
        .separator()
        .quit_with_text(ta("Quit {app}"))
        .build()?;
    let file = SubmenuBuilder::new(app, t("File"))
        .item(&new_chat)
        .separator()
        .close_window_with_text(t("Close Window"))
        .build()?;
    let edit = SubmenuBuilder::new(app, t("Edit"))
        .undo_with_text(t("Undo"))
        .redo_with_text(t("Redo"))
        .separator()
        .cut_with_text(t("Cut"))
        .copy_with_text(t("Copy"))
        .paste_with_text(t("Paste"))
        .select_all_with_text(t("Select All"))
        .build()?;
    let view = SubmenuBuilder::new(app, t("View"))
        .fullscreen_with_text(t("Enter Full Screen"))
        .build()?;
    let window = SubmenuBuilder::new(app, t("Window"))
        .minimize_with_text(t("Minimize"))
        .maximize_with_text(t("Zoom"))
        .build()?;
    let diagnostics = MenuItemBuilder::with_id("diagnostics", t("Send diagnostics…")).build(app)?;
    let help = SubmenuBuilder::new(app, t("Help"))
        .item(&diagnostics)
        .build()?;
    let menu = MenuBuilder::new(app)
        .items(&[&app_menu, &file, &edit, &view, &window, &help])
        .build()?;
    app.set_menu(menu)?;
    Ok(())
}

/// The menus in another language (the page's pick, or the Mac's at start).
pub fn set_lang(app: &AppHandle, lang: &str) -> tauri::Result<()> {
    build(app, gtm_core::i18n::lang_from(Some(lang)))
}

pub fn make(app: &AppHandle) -> tauri::Result<()> {
    build(app, "en")?;
    app.on_menu_event(|app, e| {
        let id = e.id().as_ref();
        if id == "diagnostics" {
            let h = app.clone();
            std::thread::spawn(move || {
                if let Err(e) = crate::recover::diagnostics(&h) {
                    eprintln!("gtm desktop: diagnostics: {e}");
                }
            });
            return;
        }
        if !matches!(id, "settings" | "new-chat") {
            return;
        }
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.show();
            let _ = w.set_focus();
            let _ = w.eval(format!(
                "window.dispatchEvent(new CustomEvent('gtm:menu', {{ detail: '{id}' }}))"
            ));
        }
    });
    Ok(())
}
