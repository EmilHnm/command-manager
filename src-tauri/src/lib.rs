pub mod agents;
pub mod argv;
pub mod backup;
pub mod clock;
pub mod db;
pub mod error;
pub mod files;
pub mod keybindings;
pub mod os_history;
pub mod process;
pub mod pty;
pub mod pty_host;
pub mod ssh;
pub mod template;
#[cfg(windows)]
pub mod windows_launch;

#[cfg(feature = "desktop")]
mod app;
#[cfg(feature = "desktop")]
pub mod ipc;

#[cfg(feature = "desktop")]
mod desktop {
    use crate::app;
    use crate::db;
    use crate::ipc;
    use crate::ipc::events;
    use crate::process;
    use crate::pty::backpressure::IpcPipe;
    use base64::Engine;
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, TrayIconBuilder, TrayIconEvent};
    use tauri::{Emitter, Manager};
    use tauri_plugin_autostart::MacosLauncher;

    pub fn run() {
        tauri::Builder::default()
            .manage(app::shutdown::ShutdownState::default())
            .manage(app::explorer_menu::PendingDirs::default())
            .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
                app::single_instance::on_second_instance(app, &argv);
            }))
            .plugin(tauri_plugin_autostart::init(
                MacosLauncher::LaunchAgent,
                Some(vec![app::autostart::AUTOSTART_ARG]),
            ))
            .plugin(tauri_plugin_clipboard_manager::init())
            .plugin(tauri_plugin_drag::init())
            .setup(|app| {
                let show_item =
                    MenuItem::with_id(app, "show", "Mở Command Manager", true, None::<&str>)?;
                let quit_item =
                    MenuItem::with_id(app, "quit", "Thoát hoàn toàn", true, None::<&str>)?;
                let tray_menu = Menu::with_items(app, &[&show_item, &quit_item])?;
                let mut tray = TrayIconBuilder::with_id("main-tray")
                    .menu(&tray_menu)
                    .tooltip("Command Manager")
                    .show_menu_on_left_click(false)
                    .on_menu_event(|app, event| match event.id().as_ref() {
                        "show" => {
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.show();
                                let _ = window.unminimize();
                                let _ = window.set_focus();
                            }
                        }
                        "quit" => app::shutdown::request(app, false),
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::DoubleClick {
                            button: MouseButton::Left,
                            ..
                        } = event
                        {
                            if let Some(window) = tray.app_handle().get_webview_window("main") {
                                let _ = window.show();
                                let _ = window.unminimize();
                                let _ = window.set_focus();
                            }
                        }
                    });
                if let Some(icon) = app.default_window_icon() {
                    tray = tray.icon(icon.clone());
                }
                tray.build(app)?;

                if let Some(dir) = app::explorer_menu::open_dir_arg(std::env::args()) {
                    app.state::<app::explorer_menu::PendingDirs>().push(dir);
                }
                app::explorer_menu::refresh();

                if app::autostart::launched_by_os_autostart() {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.hide();
                    }
                }

                let dir = app::data_dir(app.handle()).map_err(|e| e.to_string())?;
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let db = db::Db::open(dir.join("app.db")).map_err(|e| e.to_string())?;
                let processes = process::manager::ProcessManager::new();
                let (tx, mut rx) = tokio::sync::mpsc::channel::<(String, Vec<u8>)>(32);
                let ipc_pipe = IpcPipe::new(tx);
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    while let Some(first) = rx.recv().await {
                        // Whatever queued up while the webview was busy goes
                        // out as one event per terminal.
                        let mut queued = vec![first];
                        while let Ok(next) = rx.try_recv() {
                            queued.push(next);
                        }
                        for (id, data) in crate::pty::backpressure::coalesce(queued) {
                            let b64 = base64::engine::general_purpose::STANDARD.encode(data);
                            let _ = handle.emit(
                                events::PTY_DATA,
                                serde_json::json!({ "run_event_id": id, "b64": b64 }),
                            );
                        }
                    }
                });
                let (backend, host_state) = ipc::pty_host::backend_for(&db, ipc_pipe.clone());
                app.manage(ipc::AppState {
                    db,
                    processes,
                    ipc: ipc_pipe,
                    backend,
                });
                app.manage(host_state);
                // Terminals the PTY host kept running while the app was away.
                ipc::pty_host::adopt_all(app.handle());
                app.manage(ipc::ssh::SshState::new(app.handle(), &dir));
                app.manage(ipc::files::FilesState::new(app.handle()));
                app.manage(ipc::agents::AgentsState::new(app.handle()));

                let handle = app.handle().clone();
                let state = app.state::<ipc::AppState>();
                let _ =
                    app::autostart::start_autostart_groups(&state.db, &state.processes, |gid| {
                        ipc::commands::start_group_inner(&handle, gid).map(|_| ())
                    });
                Ok(())
            })
            .on_window_event(|window, event| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    if window.label() != "main" {
                        return;
                    }
                    api.prevent_close();
                    let shutdown_state = window.state::<app::shutdown::ShutdownState>();
                    if shutdown_state.is_started() {
                        app::shutdown::request(window.app_handle(), true);
                    } else {
                        let _ = window.emit(events::CLOSE_REQUESTED, ());
                    }
                }
            })
            .invoke_handler(tauri::generate_handler![
                ipc::commands::commands_list,
                ipc::commands::commands_create,
                ipc::commands::commands_update,
                ipc::commands::commands_delete,
                ipc::commands::commands_set_quick_access,
                ipc::commands::templates_list,
                ipc::commands::templates_create,
                ipc::commands::templates_update,
                ipc::commands::templates_delete,
                ipc::commands::template_preview,
                ipc::commands::template_preset_save,
                ipc::commands::template_preset_delete,
                ipc::commands::template_run,
                ipc::commands::groups_list,
                ipc::commands::groups_create,
                ipc::commands::groups_update,
                ipc::commands::groups_delete,
                ipc::commands::groups_memberships,
                ipc::commands::groups_set_memberships,
                ipc::commands::groups_set_autostart,
                ipc::commands::sessions_list,
                ipc::commands::session_events,
                ipc::commands::history_list,
                ipc::commands::history_delete,
                ipc::commands::history_clear,
                ipc::commands::history_os_sources,
                ipc::commands::history_import_os,
                ipc::commands::history_record_typed,
                ipc::commands::process_list,
                ipc::commands::session_start,
                ipc::commands::command_run,
                ipc::commands::terminal_open,
                ipc::commands::terminal_profiles,
                ipc::commands::explorer_menu_status,
                ipc::commands::explorer_menu_set,
                ipc::commands::app_take_open_dirs,
                ipc::commands::session_stop,
                ipc::commands::process_stop,
                ipc::commands::pty_resize,
                ipc::commands::pty_write,
                ipc::commands::pty_reattach,
                ipc::commands::backup_export,
                ipc::commands::backup_info,
                ipc::commands::backup_verify_bytes,
                ipc::commands::backup_import,
                ipc::commands::backup_import_bytes,
                ipc::commands::settings_get,
                ipc::commands::settings_set,
                ipc::commands::keybindings_get,
                ipc::commands::keybindings_set,
                ipc::commands::keybindings_reset,
                ipc::commands::keybindings_parse,
                ipc::commands::keybindings_export,
                ipc::commands::autostart_os_is_enabled,
                ipc::commands::autostart_os_set,
                ipc::pty_host::pty_host_status,
                ipc::pty_host::app_quit,
                ipc::commands::clipboard_read_text,
                ipc::commands::clipboard_write_text,
                ipc::commands::app_toggle_devtools,
                ipc::commands::app_hide,
                ipc::commands::app_shutdown,
                ipc::commands::open_url,
                ipc::ssh::ssh_hosts_list,
                ipc::ssh::ssh_hosts_create,
                ipc::ssh::ssh_hosts_update,
                ipc::ssh::ssh_hosts_delete,
                ipc::ssh::ssh_config_scan,
                ipc::ssh::ssh_secret_status,
                ipc::ssh::ssh_forget_secret,
                ipc::ssh::ssh_forget_host_key,
                ipc::ssh::ssh_test_connection,
                ipc::ssh::ssh_terminal_open,
                ipc::ssh::ssh_terminal_reconnect,
                ipc::ssh::ssh_disconnect,
                ipc::ssh::ssh_hostkey_respond,
                ipc::ssh::ssh_auth_respond,
                ipc::keychain::ssh_keychain_list,
                ipc::keychain::ssh_key_import,
                ipc::keychain::ssh_key_generate,
                ipc::keychain::ssh_key_rename,
                ipc::keychain::ssh_key_delete,
                ipc::keychain::ssh_identity_create,
                ipc::keychain::ssh_identity_update,
                ipc::keychain::ssh_identity_delete,
                ipc::files::fs_home,
                ipc::files::fs_list,
                ipc::files::fs_mkdir,
                ipc::files::fs_rename,
                ipc::files::fs_delete,
                ipc::files::fs_open_local,
                ipc::files::fs_open_remote,
                ipc::files::fs_edit_list,
                ipc::files::fs_edit_push,
                ipc::files::fs_edit_stop,
                ipc::files::transfer_start,
                ipc::files::transfer_resolve,
                ipc::files::transfer_cancel,
                ipc::files::transfer_retry,
                ipc::files::transfer_list,
                ipc::files::transfer_get,
                ipc::files::transfer_clear_finished,
                ipc::agents::agents_detect,
                ipc::agents::agents_profile_save,
                ipc::agents::agents_project_open,
                ipc::agents::agents_project_list,
                ipc::agents::agents_project_get,
                ipc::agents::agents_project_save,
                ipc::agents::agents_run_list,
                ipc::agents::agents_run_get,
                ipc::agents::agents_run_start,
                ipc::agents::agents_run_update,
                ipc::agents::agents_run_pause,
                ipc::agents::agents_run_stop,
                ipc::agents::agents_run_resume,
                ipc::agents::agents_run_set_limits,
                ipc::agents::agents_plan_approve,
                ipc::agents::agents_plan_revise,
                ipc::agents::agents_run_merge,
                ipc::agents::agents_run_keep,
                ipc::agents::agents_run_follow_up,
                ipc::agents::agents_run_set_models,
                ipc::agents::agents_tasks_reassign,
                ipc::agents::agents_task_set_timeout,
                ipc::agents::agents_models,
                ipc::agents::agents_pr_draft,
                ipc::agents::agents_pr_ai_draft,
                ipc::agents::agents_run_fix_push,
                ipc::agents::agents_research_answer,
                ipc::agents::agents_leader_chat,
                ipc::agents::agents_research_again,
                ipc::agents::agents_push_failure_dismiss,
                ipc::agents::agents_run_open_prs,
                ipc::agents::agents_task_rereview,
                ipc::agents::agents_run_attach_pr,
                ipc::agents::agents_run_verify_prs,
                ipc::agents::agents_pr_pending,
                ipc::agents::agents_run_push_prs,
                ipc::agents::agents_run_ai_push,
                ipc::agents::agents_human_submit,
                ipc::agents::agents_human_reprepare,
                ipc::agents::agents_human_chat,
                ipc::agents::agents_human_attach,
                ipc::agents::agents_human_file,
                ipc::agents::agents_run_discard,
                ipc::agents::agents_run_clean_worktrees,
                ipc::agents::agents_run_commits,
                ipc::agents::agents_run_squash,
                ipc::agents::agents_run_delete,
                ipc::agents::agents_run_diffstat,
                ipc::agents::agents_run_diff,
                ipc::agents::agents_task_retry,
                ipc::agents::agents_task_skip,
                ipc::agents::agents_task_reassign,
                ipc::agents::agents_task_request_fix,
                ipc::agents::agents_task_approve,
                ipc::agents::agents_task_diff,
                ipc::agents::agents_open_log,
                ipc::commands::fs_read_folder_files,
                ipc::commands::dialog_pick_folder,
            ])
            .run(tauri::generate_context!())
            .expect("error while running Command Manager");
    }
}

#[cfg(feature = "desktop")]
pub fn run() {
    desktop::run();
}
