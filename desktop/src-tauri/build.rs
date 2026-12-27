// The app's own commands (the Public address window's) get permissions of their own (allow-tunnel-status, …), so only
// a window granted them in capabilities/ can call them (stage 7.3e).
fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "tunnel_status",
            "tunnel_save",
            "tunnel_set_on",
            "tunnel_install",
            // window.gtmDesktop (bridge.rs): the main window gets these from the app's own address only.
            "desk_notify",
            "desk_server_use",
            "desk_backup_status",
            "desk_backup_pick_folder",
            "desk_backup_set_auto",
            "desk_backup_now",
            "desk_backup_show_code",
            "desk_backup_restore",
            "desk_backup_list",
            "desk_backup_export",
            "desk_diagnostics",
            "desk_crash_reports",
            "desk_alive",
            // The start page's problem and recover screens (recover.rs): only that local page gets it.
            "desk_recover",
            "desk_ai_list",
            "desk_ai_login",
            "desk_ai_install",
            "desk_ai_set_key",
            "desk_ai_remove_key",
            "desk_ai_set_choice",
            "desk_ai_ask",
            "desk_set_lang",
            "desk_start_at_login",
            // The menu bar panel (quick.rs): only that window gets these.
            "desk_quick_report",
            "desk_open_main",
            "desk_quick_hide",
        ]),
    ))
    .expect("tauri build");
}
