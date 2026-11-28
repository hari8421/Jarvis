use std::sync::Arc;

use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_autostart::ManagerExt;

use crate::error::AppError;
use crate::models::api::{
    self, ActionRequired, ActionResult, ApiChatResponse, ApiPendingAction, ApiReminder,
    ApiScrapeResult, ApiSystemInfo, ApiTask, ModelsResponse, OkResult, ProviderKindDto, PulseItem,
};
use crate::models::{
    AttachmentContext, ChatMessage, ChatRequest, ChatResponse, PendingAction, ProviderInfo,
    PulseEvent, Reminder, ScrapeResult, Settings, SystemInfo, Task,
};
use crate::{agent, file_analysis, news, scrape, system_info, tools, Service};

type CommandResult<T> = Result<T, String>;

pub(crate) fn to_api_chat(response: ChatResponse) -> ApiChatResponse {
    let action_required = response.pending_actions.first().map(|action| ActionRequired {
        id: action.id.clone(),
        tool: action.tool.clone(),
        description: action.summary.clone(),
    });
    ApiChatResponse {
        message: ChatMessage {
            role: "assistant".to_string(),
            content: response.reply,
        },
        action_required,
        model: response.model,
        provider: Some(response.provider),
    }
}

pub(crate) fn to_models_response(settings: &Settings, providers: Vec<ProviderInfo>) -> ModelsResponse {
    let requested = ProviderKindDto::parse(&settings.provider);
    let detected_kind = providers
        .iter()
        .find(|provider| provider.loaded_model.is_some())
        .map(|provider| ProviderKindDto::parse(&provider.kind))
        .or_else(|| {
            providers
                .iter()
                .find(|provider| provider.kind == "ollama" && !provider.models.is_empty())
                .map(|_| ProviderKindDto::Ollama)
        })
        .or_else(|| {
            providers
                .iter()
                .find(|provider| provider.kind == "lm_studio" && !provider.models.is_empty())
                .map(|_| ProviderKindDto::LmStudio)
        })
        .unwrap_or(ProviderKindDto::None);
    let provider = match requested {
        ProviderKindDto::Auto => detected_kind,
        other => other,
    };
    let models = providers
        .into_iter()
        .flat_map(|info| {
            let kind = ProviderKindDto::parse(&info.kind);
            let loaded = info.loaded_model;
            info.models.into_iter().map(move |id| {
                let is_loaded = loaded.as_deref() == Some(id.as_str());
                api::ModelInfo {
                    id: id.clone(),
                    provider: kind.clone(),
                    name: id,
                    size: None,
                    loaded: is_loaded,
                }
            })
        })
        .collect();
    ModelsResponse { provider, models }
}

#[tauri::command]
pub async fn chat(
    service: tauri::State<'_, Arc<Service>>,
    message: String,
    history: Option<Vec<ChatMessage>>,
    model: Option<String>,
    provider: Option<String>,
    attachments: Option<Vec<AttachmentContext>>,
) -> CommandResult<ApiChatResponse> {
    let response = agent::chat(
        &service,
        ChatRequest {
            message,
            history: history.unwrap_or_default(),
            model,
            provider,
            attachments: attachments.unwrap_or_default(),
        },
    )
    .await?;
    Ok(to_api_chat(response))
}

#[tauri::command]
pub fn analyze_attachment(name: String, mime: String, data_base64: String) -> CommandResult<AttachmentContext> {
    file_analysis::analyze(&name, &mime, &data_base64).map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn list_models(
    service: tauri::State<'_, Arc<Service>>,
) -> CommandResult<ModelsResponse> {
    let settings = service.settings()?;
    let providers = service.providers.list_models(&settings).await?;
    Ok(to_models_response(&settings, providers))
}

#[tauri::command]
pub fn list_tasks(service: tauri::State<'_, Arc<Service>>) -> CommandResult<Vec<ApiTask>> {
    let tasks = service.store().list_tasks()?;
    Ok(tasks.iter().map(ApiTask::from).collect())
}

#[tauri::command]
pub fn create_task(
    service: tauri::State<'_, Arc<Service>>,
    title: String,
    notes: Option<String>,
    due_at: Option<String>,
    recurrence: Option<String>,
    execute: Option<bool>,
) -> CommandResult<ApiTask> {
    let due_at = due_at.and_then(|value| api::parse_iso(&value));
    let execute = execute.unwrap_or_else(|| crate::models::looks_like_agent_prompt(&title));
    let task = service
        .store()
        .create_task(title, notes, due_at, recurrence.as_deref(), execute)?;
    Ok(ApiTask::from(&task))
}

#[tauri::command]
pub fn complete_task(
    service: tauri::State<'_, Arc<Service>>,
    id: String,
) -> CommandResult<ApiTask> {
    let task: Task = service.store().complete_task(&id)?;
    Ok(ApiTask::from(&task))
}

#[tauri::command]
pub fn delete_task(
    service: tauri::State<'_, Arc<Service>>,
    id: String,
) -> CommandResult<OkResult> {
    if !service.store().delete_task(&id)? {
        return Err(AppError::NotFound(format!("task {id} not found")).into());
    }
    Ok(OkResult { ok: true })
}

#[tauri::command]
pub fn list_reminders(
    service: tauri::State<'_, Arc<Service>>,
) -> CommandResult<Vec<ApiReminder>> {
    let reminders = service.store().list_reminders()?;
    Ok(reminders.iter().map(ApiReminder::from).collect())
}

#[tauri::command]
pub fn create_reminder(
    service: tauri::State<'_, Arc<Service>>,
    title: String,
    remind_at: Option<String>,
    recurrence: Option<String>,
) -> CommandResult<ApiReminder> {
    let due_at = match remind_at {
        Some(value) => Some(api::parse_iso(&value).ok_or_else(|| {
            AppError::InvalidInput("remind_at must be an RFC 3339 timestamp".into())
        })?),
        None => None,
    };
    if due_at.is_none() && recurrence.as_deref().unwrap_or("").trim().is_empty() {
        return Err(AppError::InvalidInput(
            "remind_at or recurrence is required".into(),
        )
        .into());
    }
    let reminder: Reminder = service
        .store()
        .create_reminder(title, due_at, None, recurrence.as_deref())?;
    Ok(ApiReminder::from(&reminder))
}

#[tauri::command]
pub fn delete_reminder(
    service: tauri::State<'_, Arc<Service>>,
    id: String,
) -> CommandResult<OkResult> {
    if !service.store().delete_reminder(&id)? {
        return Err(AppError::NotFound(format!("reminder {id} not found")).into());
    }
    Ok(OkResult { ok: true })
}

#[tauri::command]
pub async fn get_news() -> CommandResult<Vec<api::ApiNewsItem>> {
    let items = news::top_stories(8).await?;
    Ok(items.iter().map(api::ApiNewsItem::from).collect())
}

#[tauri::command]
pub async fn scrape_url(url: String) -> CommandResult<ApiScrapeResult> {
    let document = scrape::fetch_document(&url, scrape::MAX_CHARS).await?;
    Ok(ApiScrapeResult::from(&ScrapeResult {
        url,
        content: document.format(),
    }))
}

#[tauri::command]
pub fn get_pulse(service: tauri::State<'_, Arc<Service>>) -> CommandResult<Option<PulseItem>> {
    let pulse: Option<PulseEvent> = service
        .scheduler
        .lock()
        .map_err(|_| AppError::InvalidInput("scheduler lock poisoned".to_string()))?
        .current_pulse
        .clone();
    Ok(pulse.as_ref().map(PulseItem::from))
}

#[tauri::command]
pub fn pending_actions(
    service: tauri::State<'_, Arc<Service>>,
) -> CommandResult<Vec<ApiPendingAction>> {
    let actions = service.store().list_pending_actions()?;
    Ok(actions.iter().map(ApiPendingAction::from).collect())
}

#[tauri::command]
pub async fn approve_action(
    service: tauri::State<'_, Arc<Service>>,
    id: String,
) -> CommandResult<ActionResult> {
    let action = resolve_action(&service, &id, true).await?;
    Ok(ActionResult {
        ok: true,
        message: format!("Approved {}", action.tool),
    })
}

#[tauri::command]
pub async fn deny_action(
    service: tauri::State<'_, Arc<Service>>,
    id: String,
) -> CommandResult<OkResult> {
    let _action: PendingAction = resolve_action(&service, &id, false).await?;
    Ok(OkResult { ok: true })
}

pub async fn resolve_action(
    service: &Service,
    id: &str,
    approve: bool,
) -> Result<PendingAction, AppError> {
    let action = service.store().resolve_action(id, approve)?;
    if approve {
        tools::execute(service, &action.tool, &action.arguments).await?;
        service.store().consume_action(id)?;
    }
    Ok(action)
}

#[tauri::command]
pub fn get_settings(service: tauri::State<'_, Arc<Service>>) -> CommandResult<Settings> {
    service.settings().map_err(Into::into)
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    service: tauri::State<'_, Arc<Service>>,
    settings: Settings,
) -> CommandResult<Settings> {
    let saved = service.update_settings(settings)?;
    let autolaunch = app.autolaunch();
    match autolaunch.is_enabled() {
        Ok(enabled) if enabled && !saved.autostart => {
            let _ = autolaunch.disable();
        }
        Ok(enabled) if !enabled && saved.autostart => {
            let _ = autolaunch.enable();
        }
        Err(error) => eprintln!("[jarvis] autostart query failed: {error}"),
        _ => {}
    }
    Ok(saved)
}

#[tauri::command]
pub fn get_system_info() -> CommandResult<ApiSystemInfo> {
    let info: SystemInfo = system_info::get_system_info()?;
    Ok(ApiSystemInfo::from(&info))
}

#[tauri::command]
pub fn toggle_dashboard(app: AppHandle) -> CommandResult<bool> {
    Ok(toggle_dashboard_inner(&app))
}

pub fn toggle_dashboard_inner(app: &AppHandle) -> bool {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
            false
        } else {
            let _ = window.show();
            let _ = window.set_focus();
            true
        }
    } else {
        false
    }
}

#[tauri::command]
pub fn quit_app(app: AppHandle) -> CommandResult<()> {
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub fn test_walk(
    app: AppHandle,
    service: tauri::State<'_, Arc<Service>>,
) -> CommandResult<OkResult> {
    let event = crate::models::WalkEvent {
        id: uuid::Uuid::new_v4().to_string(),
        kind: "test".to_string(),
        title: "JARVIS".to_string(),
        message: "Walking avatar test — reminders and scheduled tasks look like this.".to_string(),
        due_at: None,
        created_at: crate::models::now_secs(),
    };
    if let Ok(mut guard) = service.scheduler.lock() {
        guard.last_walk = Some(event.clone());
    }
    let _ = app.emit("jarvis-walk", &event);
    if service.settings().map(|settings| settings.sound_enabled).unwrap_or(true) {
        crate::sound::play_notification();
    }
    Ok(OkResult { ok: true })
}

#[tauri::command]
pub fn tool_registry() -> CommandResult<Value> {
    serde_json::to_value(tools::tool_specs()).map_err(|error| error.to_string())
}
