#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod mcp;
mod settings;
mod shortcuts;
mod tray;
mod vault;
mod windows;

use tauri::Manager;
use tauri_plugin_autostart::MacosLauncher;

use vault::state::AppState;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            windows::show_dashboard(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--autostart".into()]),
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let app_dir = handle
                .path()
                .app_data_dir()
                .expect("could not resolve app data dir");
            let state = AppState::new(app_dir, handle.clone());
            app.manage(state);

            tray::build(&handle)?;

            let state_ref = handle.state::<AppState>();
            let (qa_shortcut, qs_shortcut) = {
                let settings = state_ref.settings.lock().unwrap();
                (
                    settings.quick_access_shortcut.clone(),
                    settings.quick_save_shortcut.clone(),
                )
            };
            if let Err(e) = shortcuts::apply(&handle, &qa_shortcut, &qs_shortcut) {
                eprintln!("failed to register global shortcuts: {e}");
            }

            // Windows stores the autostart entry as an absolute path to the executable, so it
            // goes stale the moment the app is reinstalled, moved, or (during development) run
            // from a different build directory — leaving login pointed at a binary that may not
            // even exist any more. Re-assert it on every launch so it always names this exe.
            {
                use tauri_plugin_autostart::ManagerExt;
                let wants_autostart = state_ref.settings.lock().unwrap().autostart;
                let autolaunch = handle.autolaunch();
                let result = if wants_autostart {
                    autolaunch.enable()
                } else {
                    autolaunch.disable()
                };
                if let Err(e) = result {
                    eprintln!("failed to refresh autostart registration: {e}");
                }
            }

            vault::try_restore_cached_unlock(&state_ref);

            // Local-only MCP endpoint so AI agents can ask for scoped vault access.
            mcp::server::spawn(app.handle().clone());

            // Windows passes this flag when it launches Hush at login (see the autostart
            // plugin registration above) — that launch should stay silent in the tray.
            // Any other launch (Start Menu, desktop shortcut, taskbar pin) is the user
            // deliberately opening the app, so it should show the dashboard immediately —
            // exactly like every other Windows application does.
            let launched_at_login = std::env::args().any(|a| a == "--autostart");
            if !launched_at_login {
                windows::show_dashboard(&handle);
            }

            let ticker_handle = handle.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(15));
                let state = ticker_handle.state::<AppState>();
                vault::maybe_auto_lock(&state);
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::vault_commands::vault_status,
            commands::vault_commands::init_vault,
            commands::vault_commands::unlock_vault,
            commands::vault_commands::lock_vault,
            commands::vault_commands::change_pin,
            commands::vault_commands::list_secrets,
            commands::vault_commands::pin_length,
            commands::vault_commands::get_secret,
            commands::vault_commands::search_flat,
            commands::vault_commands::create_key,
            commands::vault_commands::rename_key,
            commands::vault_commands::set_favorite,
            commands::vault_commands::set_category,
            commands::vault_commands::delete_key,
            commands::vault_commands::add_value,
            commands::vault_commands::add_value_by_name,
            commands::vault_commands::update_value,
            commands::vault_commands::delete_value,
            commands::vault_commands::copy_value,
            commands::vault_commands::reveal_value,
            commands::vault_commands::notify_activity,
            commands::vault_commands::list_projects,
            commands::vault_commands::create_project,
            commands::vault_commands::rename_project,
            commands::vault_commands::delete_project,
            commands::settings_commands::get_settings,
            commands::settings_commands::update_settings,
            commands::settings_commands::export_vault,
            commands::settings_commands::import_vault,
            commands::settings_commands::hide_window,
            commands::settings_commands::set_window_height,
            commands::settings_commands::show_dashboard,
            commands::mcp_commands::list_pending_connections,
            commands::mcp_commands::list_approved_connections,
            commands::mcp_commands::approve_connection,
            commands::mcp_commands::deny_connection,
            commands::mcp_commands::revoke_connection,
            commands::mcp_commands::get_mcp_server_info,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app_handle, event| {
            // Closing the dashboard (or any popup) destroys that window to free its WebView2
            // renderer, but Hush itself keeps running from the tray — never exit on that alone.
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
                api.prevent_exit();
            }
        });
}
