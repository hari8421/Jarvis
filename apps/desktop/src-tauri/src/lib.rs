mod agent;
mod bridge;
mod commands;
mod error;
mod file_analysis;
mod models;
mod news;
mod providers;
mod scheduler;
mod schedule;
mod scrape;
mod sound;
mod store;
mod system_info;
mod tools;
mod tray;
mod web_search;
mod weather;

use std::sync::{Arc, Mutex, MutexGuard};

use tauri::Manager;
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::ShortcutState;

use error::AppError;
use models::Settings;
use providers::ProviderCache;
use scheduler::SchedulerState;
use store::Store;

pub struct Service {
    pub app: tauri::AppHandle,
    pub store: Mutex<Store>,
    pub providers: ProviderCache,
    pub scheduler: Arc<Mutex<SchedulerState>>,
}

impl Service {
    fn new(
        app: tauri::AppHandle,
        store: Store,
        scheduler: Arc<Mutex<SchedulerState>>,
    ) -> Self {
        Self {
            app,
            store: Mutex::new(store),
            providers: ProviderCache::new(),
            scheduler,
        }
    }

    pub fn store(&self) -> MutexGuard<'_, Store> {
        self.store
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn settings(&self) -> Result<Settings, AppError> {
        self.store().get_settings()
    }

    pub fn update_settings(&self, settings: Settings) -> Result<Settings, AppError> {
        self.store().update_settings(&settings)
    }
}

fn position_dock(app: &tauri::AppHandle) {
    let Some(window) = app.get_webview_window("dock") else {
        return;
    };
    let Ok(Some(monitor)) = app.primary_monitor() else {
        return;
    };
    let scale = monitor.scale_factor();
    let position = monitor.position();
    let size = monitor.size();
    let (mx, my) = (position.x, position.y);
    let (mw, mh) = (size.width as i32, size.height as i32);
    let width = 880.0 * scale;
    let height = 160.0 * scale;
    let x = mx + (mw - width as i32) / 2;
    let y = my + mh - height as i32 - (12.0 * scale) as i32;
    let _ = window.set_size(tauri::Size::Physical(tauri::PhysicalSize::new(
        width as u32,
        height as u32,
    )));
    let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition::new(x, y)));
}

fn apply_autostart(app: &tauri::AppHandle, settings: &Settings) {
    let autolaunch = app.autolaunch();
    match autolaunch.is_enabled() {
        Ok(enabled) if enabled && !settings.autostart => {
            let _ = autolaunch.disable();
        }
        Ok(enabled) if !enabled && settings.autostart => {
            let _ = autolaunch.enable();
        }
        Err(error) => eprintln!("[jarvis] autostart query failed: {error}"),
        _ => {}
    }
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let shortcut = tauri_plugin_global_shortcut::Builder::new()
        .with_shortcut("CommandOrControl+Shift+J")?
        .with_handler(|app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                commands::toggle_dashboard_inner(app);
            }
        })
        .build();

    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(shortcut)
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            commands::chat,
            commands::analyze_attachment,
            commands::list_models,
            commands::list_tasks,
            commands::create_task,
            commands::complete_task,
            commands::delete_task,
            commands::list_reminders,
            commands::create_reminder,
            commands::delete_reminder,
            commands::get_news,
            commands::scrape_url,
            commands::get_pulse,
            commands::pending_actions,
            commands::approve_action,
            commands::deny_action,
            commands::get_settings,
            commands::update_settings,
            commands::get_system_info,
            commands::toggle_dashboard,
            commands::quit_app,
            commands::test_walk,
            commands::tool_registry,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let db_path = app.path().app_data_dir()?.join("jarvis.sqlite");
            let store = Store::open(db_path)?;
            let settings = store.get_settings()?;
            apply_autostart(&handle, &settings);

            let scheduler = Arc::new(Mutex::new(SchedulerState::default()));
            let service = Arc::new(Service::new(handle.clone(), store, scheduler.clone()));
            app.manage(service.clone());

            position_dock(&handle);
            tray::setup(&handle)?;

            let bridge_service = service.clone();
            let bridge_scheduler = scheduler.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) = bridge::start(bridge_service, bridge_scheduler).await {
                    eprintln!("[jarvis] local bridge failed: {error}");
                }
            });

            scheduler::spawn(handle, service, scheduler);
            Ok(())
        })
        .run(tauri::generate_context!())?;
    Ok(())
}
