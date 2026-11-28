use std::sync::{Arc, Mutex};

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use tauri::Emitter;
use tower_http::cors::{Any, CorsLayer};

use crate::error::AppError;
use crate::models::api::{
    self, ActionResult, ApiChatRequest, ApiChatResponse, ApiNewsItem, ApiPendingAction,
    ApiReminder, ApiScrapeResult, ApiSystemInfo, ApiTask, ModelsResponse, OkResult, PulseItem,
    PulseKind,
};
use crate::models::{now_secs, ChatRequest, Settings, WalkEvent};
use crate::scheduler::SchedulerState;
use crate::system_info;
use crate::{agent, commands, news, scrape, Service};

#[derive(Clone)]
pub struct BridgeState {
    pub service: Arc<Service>,
    pub scheduler: Arc<Mutex<SchedulerState>>,
}

struct ApiError(AppError);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = StatusCode::from_u16(self.0.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        (status, Json(json!({ "error": self.0.to_string() }))).into_response()
    }
}

impl From<AppError> for ApiError {
    fn from(value: AppError) -> Self {
        Self(value)
    }
}

#[derive(Debug, Deserialize)]
struct CreateTaskBody {
    title: String,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    due_at: Option<String>,
    #[serde(default)]
    recurrence: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CreateReminderBody {
    title: String,
    #[serde(default)]
    remind_at: Option<String>,
    #[serde(default)]
    recurrence: Option<String>,
    #[serde(default)]
    task_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ScrapeBody {
    url: String,
}

#[derive(Debug, Deserialize)]
struct WalkBody {
    message: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    kind: Option<String>,
}

pub async fn start(service: Arc<Service>, scheduler: Arc<Mutex<SchedulerState>>) -> Result<(), AppError> {
    let settings = service.settings()?;
    let bind_ip = if settings.bridge_expose_lan {
        "0.0.0.0"
    } else {
        "127.0.0.1"
    };
    let addr = format!("{bind_ip}:{}", settings.bridge_port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let router = Router::new()
        .route("/health", get(health))
        .route("/api/models", get(models))
        .route("/api/chat", post(chat))
        .route("/api/tasks", get(list_tasks).post(create_task))
        .route("/api/tasks/:id/complete", post(complete_task))
        .route("/api/tasks/:id", delete(remove_task))
        .route("/api/reminders", get(list_reminders).post(create_reminder))
        .route("/api/reminders/:id", delete(remove_reminder))
        .route("/api/news", get(get_news))
        .route("/api/scrape", post(scrape_url))
        .route("/api/pulse", get(get_pulse))
        .route("/api/walk", post(trigger_walk))
        .route("/api/walk/last", get(last_walk))
        .route("/api/actions", get(pending_actions))
        .route("/api/actions/:id/approve", post(approve_action))
        .route("/api/actions/:id/deny", post(deny_action))
        .route("/api/settings", get(get_settings).put(update_settings))
        .route("/api/system-info", get(system_info_route))
        .layer(cors)
        .with_state(BridgeState { service, scheduler });

    axum::serve(listener, router).await?;
    Ok(())
}

async fn health() -> Json<api::Health> {
    Json(api::Health {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

async fn models(State(state): State<BridgeState>) -> Result<Json<ModelsResponse>, ApiError> {
    let settings = state.service.settings()?;
    let providers = state.service.providers.list_models(&settings).await?;
    Ok(Json(commands::to_models_response(&settings, providers)))
}

async fn chat(
    State(state): State<BridgeState>,
    Json(body): Json<ApiChatRequest>,
) -> Result<Json<ApiChatResponse>, ApiError> {
    let (message, history) = split_messages(body.messages)?;
    let response = agent::chat(
        &state.service,
        ChatRequest {
            message,
            history,
            model: body.model,
            provider: body.provider.map(|provider| provider.as_str().to_string()),
            attachments: body.attachments,
        },
    )
    .await?;
    Ok(Json(commands::to_api_chat(response)))
}

fn split_messages(
    messages: Vec<crate::models::ChatMessage>,
) -> Result<(String, Vec<crate::models::ChatMessage>), ApiError> {
    if messages.is_empty() {
        return Err(ApiError(AppError::InvalidInput(
            "messages must not be empty".into(),
        )));
    }
    let mut history = messages;
    let last = history
        .pop()
        .ok_or_else(|| ApiError(AppError::InvalidInput("messages must not be empty".into())))?;
    if last.role != "user" {
        return Err(ApiError(AppError::InvalidInput(
            "the final message must have role=user".into(),
        )));
    }
    Ok((last.content, history))
}

async fn list_tasks(State(state): State<BridgeState>) -> Result<Json<Vec<ApiTask>>, ApiError> {
    let tasks = state.service.store().list_tasks()?;
    Ok(Json(tasks.iter().map(ApiTask::from).collect()))
}

async fn create_task(
    State(state): State<BridgeState>,
    Json(body): Json<CreateTaskBody>,
) -> Result<(StatusCode, Json<ApiTask>), ApiError> {
    let due_at = body.due_at.and_then(|value| api::parse_iso(&value));
    let task = state.service.store().create_task(
        body.title,
        body.notes,
        due_at,
        body.recurrence.as_deref(),
    )?;
    Ok((StatusCode::CREATED, Json(ApiTask::from(&task))))
}

async fn complete_task(
    State(state): State<BridgeState>,
    Path(id): Path<String>,
) -> Result<Json<ApiTask>, ApiError> {
    let task = state.service.store().complete_task(&id)?;
    Ok(Json(ApiTask::from(&task)))
}

async fn remove_task(
    State(state): State<BridgeState>,
    Path(id): Path<String>,
) -> Result<Json<OkResult>, ApiError> {
    if !state.service.store().delete_task(&id)? {
        return Err(ApiError(AppError::NotFound(format!("task {id} not found"))));
    }
    Ok(Json(OkResult { ok: true }))
}

async fn list_reminders(
    State(state): State<BridgeState>,
) -> Result<Json<Vec<ApiReminder>>, ApiError> {
    let reminders = state.service.store().list_reminders()?;
    Ok(Json(reminders.iter().map(ApiReminder::from).collect()))
}

async fn create_reminder(
    State(state): State<BridgeState>,
    Json(body): Json<CreateReminderBody>,
) -> Result<(StatusCode, Json<ApiReminder>), ApiError> {
    let due_at = match body.remind_at {
        Some(value) => Some(api::parse_iso(&value).ok_or_else(|| {
            ApiError(AppError::InvalidInput(
                "remind_at must be an RFC 3339 timestamp".into(),
            ))
        })?),
        None => None,
    };
    if due_at.is_none() && body.recurrence.as_deref().unwrap_or("").trim().is_empty() {
        return Err(ApiError(AppError::InvalidInput(
            "remind_at or recurrence is required".into(),
        )));
    }
    let reminder = state.service.store().create_reminder(
        body.title,
        due_at,
        body.task_id,
        body.recurrence.as_deref(),
    )?;
    Ok((StatusCode::CREATED, Json(ApiReminder::from(&reminder))))
}

async fn remove_reminder(
    State(state): State<BridgeState>,
    Path(id): Path<String>,
) -> Result<Json<OkResult>, ApiError> {
    if !state.service.store().delete_reminder(&id)? {
        return Err(ApiError(AppError::NotFound(format!(
            "reminder {id} not found"
        ))));
    }
    Ok(Json(OkResult { ok: true }))
}

async fn get_news() -> Result<Json<Vec<ApiNewsItem>>, ApiError> {
    let items = news::top_stories(8).await?;
    Ok(Json(items.iter().map(ApiNewsItem::from).collect()))
}

async fn scrape_url(Json(body): Json<ScrapeBody>) -> Result<Json<ApiScrapeResult>, ApiError> {
    let content = scrape::scrape(&body.url).await?;
    Ok(Json(ApiScrapeResult::from(&crate::models::ScrapeResult {
        url: body.url,
        content,
    })))
}

async fn get_pulse(State(state): State<BridgeState>) -> Json<PulseItem> {
    let pulse = state
        .scheduler
        .lock()
        .ok()
        .and_then(|guard| guard.current_pulse.clone());
    match pulse {
        Some(pulse) => Json(PulseItem::from(&pulse)),
        None => Json(PulseItem {
            kind: PulseKind::Idle,
            title: "JARVIS standing by".to_string(),
            body: "No pulse events yet.".to_string(),
            action_label: None,
        }),
    }
}

async fn trigger_walk(
    State(state): State<BridgeState>,
    Json(body): Json<WalkBody>,
) -> Result<Json<OkResult>, ApiError> {
    let message = body.message.trim().to_string();
    if message.is_empty() {
        return Err(ApiError(AppError::InvalidInput(
            "message must not be empty".into(),
        )));
    }
    let kind = match body.kind.as_deref() {
        Some("reminder") => "reminder",
        Some("task") => "task",
        _ => "test",
    };
    let event = WalkEvent {
        id: uuid::Uuid::new_v4().to_string(),
        kind: kind.to_string(),
        title: body.title.unwrap_or_else(|| "JARVIS".to_string()),
        message,
        due_at: None,
        created_at: now_secs(),
    };
    if let Ok(mut guard) = state.scheduler.lock() {
        guard.last_walk = Some(event.clone());
    }
    let _ = state.service.app.emit("jarvis-walk", &event);
    Ok(Json(OkResult { ok: true }))
}

async fn last_walk(State(state): State<BridgeState>) -> Json<Option<WalkEvent>> {
    Json(
        state
            .scheduler
            .lock()
            .ok()
            .and_then(|guard| guard.last_walk.clone()),
    )
}

async fn pending_actions(
    State(state): State<BridgeState>,
) -> Result<Json<Vec<ApiPendingAction>>, ApiError> {
    let actions = state.service.store().list_pending_actions()?;
    Ok(Json(actions.iter().map(ApiPendingAction::from).collect()))
}

async fn approve_action(
    State(state): State<BridgeState>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult>, ApiError> {
    let action = commands::resolve_action(&state.service, &id, true).await?;
    Ok(Json(ActionResult {
        ok: true,
        message: format!("Approved {}", action.tool),
    }))
}

async fn deny_action(
    State(state): State<BridgeState>,
    Path(id): Path<String>,
) -> Result<Json<OkResult>, ApiError> {
    commands::resolve_action(&state.service, &id, false).await?;
    Ok(Json(OkResult { ok: true }))
}

async fn get_settings(State(state): State<BridgeState>) -> Result<Json<Settings>, ApiError> {
    Ok(Json(state.service.settings()?))
}

async fn update_settings(
    State(state): State<BridgeState>,
    Json(body): Json<Settings>,
) -> Result<Json<Settings>, ApiError> {
    Ok(Json(state.service.update_settings(body)?))
}

async fn system_info_route() -> Result<Json<ApiSystemInfo>, ApiError> {
    let info = system_info::get_system_info()?;
    Ok(Json(ApiSystemInfo::from(&info)))
}
