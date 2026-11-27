use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::error::AppError;
use crate::scheduler;
use crate::Service;

pub fn setup(app: &AppHandle) -> Result<(), AppError> {
    let show = MenuItem::with_id(app, "show_dashboard", "Show Dashboard", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "toggle_pause", "Pause / Resume", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &pause, &quit])?;

    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray-icon.png"))?;

    TrayIconBuilder::with_id("jarvis-tray")
        .icon(icon)
        .menu(&menu)
        .tooltip("JARVIS")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show_dashboard" => {
                crate::commands::toggle_dashboard_inner(app);
            }
            "toggle_pause" => {
                if let Some(state) = app.try_state::<std::sync::Arc<Service>>() {
                    let paused = state
                        .scheduler
                        .lock()
                        .map(|guard| guard.paused)
                        .unwrap_or(false);
                    let _ = scheduler::pause(&state.scheduler, !paused);
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                crate::commands::toggle_dashboard_inner(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}
