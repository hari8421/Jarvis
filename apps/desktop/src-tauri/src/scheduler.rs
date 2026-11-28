use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;

use crate::error::AppError;
use crate::models::{now_secs, truncate_chars, PulseEvent, Task, TaskRun, WalkEvent};
use crate::{agent, news, sound, system_info, Service};

const MODULES: [&str; 4] = ["task", "learning", "news", "system"];
const LEARNING_PROMPTS: [&str; 6] = [
    "Pick one concept you learned recently and explain it in three sentences.",
    "Read one article in your saved list and write a one-line takeaway.",
    "Review a tool or API you used this week; list two things you missed.",
    "Practice five minutes of recall on a topic you care about.",
    "Find one small automation that would remove a repeated task.",
    "Write down one question you want your local model to research next.",
];
const DUE_CHECK_SECS: u64 = 2;
const ANNOUNCEMENT_TTL_SECS: i64 = 86_400;

#[derive(Debug)]
pub struct SchedulerState {
    pub current_pulse: Option<PulseEvent>,
    pub paused: bool,
    pub module_index: usize,
    /// Announced occurrences keyed by task id + due timestamp, with the time
    /// they were announced. Old keys are pruned so minute schedules cannot
    /// grow this set without limit.
    pub announced_tasks: HashMap<String, i64>,
    /// Agent tasks currently being answered. Prevents a fast repeat interval
    /// from starting overlapping model runs for the same task.
    pub running_tasks: HashSet<String>,
    /// Most recent walking cue, exposed on the bridge for diagnostics and companions.
    pub last_walk: Option<WalkEvent>,
}

impl Default for SchedulerState {
    fn default() -> Self {
        Self {
            current_pulse: None,
            paused: false,
            module_index: 0,
            announced_tasks: HashMap::new(),
            running_tasks: HashSet::new(),
            last_walk: None,
        }
    }
}

pub fn spawn(app: AppHandle, service: Arc<Service>, state: Arc<Mutex<SchedulerState>>) {
    let pulse_app = app.clone();
    let pulse_service = service.clone();
    let pulse_state = state.clone();
    tauri::async_runtime::spawn(async move {
        let first_index = next_index(&pulse_state);
        let initial = build_pulse(&pulse_service, first_index).await;
        publish(&pulse_app, &pulse_state, initial);

        loop {
            let seconds = pulse_service
                .settings()
                .map(|settings| settings.pulse_seconds.max(5))
                .unwrap_or(60);
            tokio::time::sleep(Duration::from_secs(seconds)).await;

            let paused = pulse_state
                .lock()
                .map(|guard| guard.paused)
                .unwrap_or(false);
            if paused {
                continue;
            }

            let index = next_index(&pulse_state);
            let pulse = build_pulse(&pulse_service, index).await;
            publish(&pulse_app, &pulse_state, pulse);
        }
    });

    let due_app = app;
    let due_service = service;
    let due_state = state;
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(DUE_CHECK_SECS)).await;
            let paused = due_state
                .lock()
                .map(|guard| guard.paused)
                .unwrap_or(false);
            if !paused {
                scan_due_events(&due_app, &due_service, &due_state);
            }
        }
    });
}

fn next_index(state: &Arc<Mutex<SchedulerState>>) -> usize {
    let mut guard = match state.lock() {
        Ok(guard) => guard,
        Err(_) => return 0,
    };
    let index = guard.module_index;
    guard.module_index = (index + 1) % MODULES.len();
    index
}

fn publish(app: &AppHandle, state: &Arc<Mutex<SchedulerState>>, pulse: PulseEvent) {
    if let Ok(mut guard) = state.lock() {
        guard.current_pulse = Some(pulse.clone());
    }
    let _ = app.emit("jarvis-pulse", &pulse);
}

/// Check reminders and scheduled tasks independently of the pulse interval so
/// JARVIS walks across the dock at the time the user set, not up to 60s later.
fn scan_due_events(app: &AppHandle, service: &Arc<Service>, state: &Arc<Mutex<SchedulerState>>) {
    let settings = service.settings().ok();
    let notifications = settings.as_ref().map(|s| s.notifications).unwrap_or(true);
    let sound_enabled = settings.as_ref().map(|s| s.sound_enabled).unwrap_or(true);
    let mut should_play_sound = false;

    let reminders = match service.store().fire_due_reminders() {
        Ok(reminders) => reminders,
        Err(error) => {
            eprintln!("[jarvis] reminder scan failed: {error}");
            Vec::new()
        }
    };
    for reminder in reminders {
        let _ = app.emit("jarvis-reminder", &reminder);
        emit_walk(
            app,
            state,
            "reminder",
            "Reminder".to_string(),
            reminder.message.clone(),
            Some(reminder.due_at),
        );
        if notifications {
            let _ = app
                .notification()
                .builder()
                .title("JARVIS Reminder")
                .body(&reminder.message)
                .show();
        }
        should_play_sound = true;
    }

    let now = now_secs();
    let tasks = match service.store().list_tasks() {
        Ok(tasks) => tasks,
        Err(error) => {
            eprintln!("[jarvis] task scan failed: {error}");
            return;
        }
    };
    for task in tasks.into_iter().filter(|task| {
        !task.completed && task.due_at.map(|due| due <= now).unwrap_or(false)
    }) {
        let occurrence = task.due_at.unwrap_or(now);
        let announcement_key = format!("{}@{}", task.id, occurrence);
        if let Ok(mut guard) = state.lock() {
            guard
                .announced_tasks
                .retain(|_, announced_at| now - *announced_at < ANNOUNCEMENT_TTL_SECS);
            if guard.announced_tasks.contains_key(&announcement_key) {
                continue;
            }
        }

        // Consume the occurrence before starting or skipping a run. If a
        // previous model call is still in flight, leaving due_at unchanged
        // would keep regenerating the same announcement key and freeze the
        // task until the in-memory key expires.
        if let Some(due) = task.due_at {
            if let Err(error) = service.store().advance_task_after_due(&task.id, due) {
                eprintln!("[jarvis] could not advance task: {error}");
                continue;
            }
        }

        if task.execute && !claim_agent_task(state, &task.id) {
            // The previous model run is still working. The occurrence above
            // was already consumed, so just suppress this duplicate.
            if let Ok(mut guard) = state.lock() {
                guard.announced_tasks.insert(announcement_key, now);
            }
            continue;
        }

        if let Ok(mut guard) = state.lock() {
            guard.announced_tasks.insert(announcement_key, now);
        }

        if task.execute {
            let task_for_run = task.clone();
            let run_app = app.clone();
            let run_service = service.clone();
            let run_state = state.clone();
            let _ = app.emit("jarvis-task-running", &task);
            emit_walk(
                app,
                state,
                "task",
                task.title.clone(),
                "Scheduled task started — JARVIS is working on the answer.".to_string(),
                task.due_at,
            );
            tauri::async_runtime::spawn(async move {
                run_agent_task(run_app, run_service, run_state, task_for_run).await;
            });
            continue;
        }

        let repeat = task
            .recurrence
            .as_deref()
            .map(|rule| format!(" · {rule}"))
            .unwrap_or_default();
        let message = format!("Task due: {}{}", task.title, repeat);
        let _ = app.emit("jarvis-task-due", &task);
        emit_walk(
            app,
            state,
            "task",
            task.title.clone(),
            message.clone(),
            task.due_at,
        );
        if notifications {
            let _ = app
                .notification()
                .builder()
                .title("JARVIS Task")
                .body(&message)
                .show();
        }
        should_play_sound = true;
    }

    if should_play_sound && sound_enabled {
        sound::play_notification();
    }
}

fn claim_agent_task(state: &Arc<Mutex<SchedulerState>>, id: &str) -> bool {
    state
        .lock()
        .map(|mut guard| guard.running_tasks.insert(id.to_string()))
        .unwrap_or(false)
}

fn release_agent_task(state: &Arc<Mutex<SchedulerState>>, id: &str) {
    if let Ok(mut guard) = state.lock() {
        guard.running_tasks.remove(id);
    }
}

async fn run_agent_task(
    app: AppHandle,
    service: Arc<Service>,
    state: Arc<Mutex<SchedulerState>>,
    task: Task,
) {
    let result = agent::run_scheduled(&service, &task.title).await;
    let (output, error) = match result {
        Ok(output) => (Some(output), None),
        Err(error) => (None, Some(error.to_string())),
    };
    let stored = service
        .store()
        .record_task_run(&task.id, output.as_deref(), error.as_deref())
        .ok()
        .flatten();
    release_agent_task(&state, &task.id);

    let Some(stored) = stored else {
        // The task was deleted while the model was running; do not announce a
        // result for an item the user no longer has.
        return;
    };

    let run = TaskRun {
        task_id: stored.id.clone(),
        title: stored.title.clone(),
        output: stored.last_output.clone().unwrap_or_default(),
        error: stored.last_error.clone(),
        ran_at: stored.last_run_at.unwrap_or_else(now_secs),
    };
    let _ = app.emit("jarvis-task-result", &run);

    let settings = service.settings().ok();
    let notifications = settings.as_ref().map(|s| s.notifications).unwrap_or(true);
    let sound_enabled = settings.as_ref().map(|s| s.sound_enabled).unwrap_or(true);
    let preview = match &run.error {
        Some(error) => format!("Task failed: {error}"),
        None => format!("Answer ready: {}", truncate_chars(&run.output, 320)),
    };
    emit_walk(
        &app,
        &state,
        "task",
        stored.title.clone(),
        preview.clone(),
        stored.due_at,
    );
    if notifications {
        let body = if run.error.is_some() {
            truncate_chars(&preview, 240)
        } else {
            truncate_chars(&run.output.replace('\n', " "), 240)
        };
        let _ = app
            .notification()
            .builder()
            .title(if run.error.is_some() {
                "JARVIS Task Failed"
            } else {
                "JARVIS Task Result"
            })
            .body(body)
            .show();
    }
    if sound_enabled {
        sound::play_notification();
    }
}

fn emit_walk(
    app: &AppHandle,
    state: &Arc<Mutex<SchedulerState>>,
    kind: &str,
    title: String,
    message: String,
    due_at: Option<i64>,
) {
    let event = WalkEvent {
        id: uuid::Uuid::new_v4().to_string(),
        kind: kind.to_string(),
        title,
        message,
        due_at,
        created_at: now_secs(),
    };
    if let Ok(mut guard) = state.lock() {
        guard.last_walk = Some(event.clone());
    }
    let _ = app.emit("jarvis-walk", &event);
    eprintln!("[jarvis] walk cue ({kind}): {}", event.message);
}

async fn build_pulse(service: &Service, index: usize) -> PulseEvent {
    let module = MODULES[index % MODULES.len()];
    let (title, body, data) = match module {
        "task" => task_pulse(service),
        "learning" => learning_pulse(index),
        "news" => news_pulse().await,
        "system" => system_pulse(service),
        _ => (
            "JARVIS standing by".into(),
            "No pulse module selected.".into(),
            json!({}),
        ),
    };

    PulseEvent {
        id: uuid::Uuid::new_v4().to_string(),
        kind: module.to_string(),
        title,
        body,
        created_at: now_secs(),
        data,
    }
}

fn task_pulse(service: &Service) -> (String, String, serde_json::Value) {
    let tasks = service.store().list_tasks().unwrap_or_default();
    let mut open: Vec<_> = tasks.into_iter().filter(|task| !task.completed).collect();
    open.sort_by_key(|task| (task.due_at.is_none(), task.due_at.unwrap_or(i64::MAX)));

    match open.first() {
        Some(task) => {
            let due = task
                .due_at
                .map(format_due)
                .unwrap_or_else(|| "no due time".to_string());
            let repeat = task
                .recurrence
                .as_deref()
                .map(|rule| format!(" · {rule}"))
                .unwrap_or_default();
            (
                "Next up".to_string(),
                format!("{} — due {}{}", task.title, due, repeat),
                json!({ "open_tasks": open.len(), "task_id": task.id }),
            )
        }
        None => (
            "Task check".to_string(),
            "Nothing open. Ask JARVIS to add a task.".to_string(),
            json!({ "open_tasks": 0 }),
        ),
    }
}

fn learning_pulse(index: usize) -> (String, String, serde_json::Value) {
    let prompt = LEARNING_PROMPTS[(index / MODULES.len()) % LEARNING_PROMPTS.len()];
    (
        "Learning nudge".to_string(),
        prompt.to_string(),
        json!({ "minutes": 5 }),
    )
}

async fn news_pulse() -> (String, String, serde_json::Value) {
    let headlines = news::top_headlines(3).await;
    (
        "Tech pulse".to_string(),
        headlines,
        json!({ "source": "hacker_news" }),
    )
}

fn system_pulse(service: &Service) -> (String, String, serde_json::Value) {
    let open_tasks = service
        .store()
        .list_tasks()
        .map(|tasks| tasks.iter().filter(|task| !task.completed).count())
        .unwrap_or(0);

    match system_info::get_system_info() {
        Ok(info) => (
            "System glance".to_string(),
            format!(
                "{} {} · {} · {} open tasks",
                info.os,
                info.arch,
                info.hostname,
                open_tasks
            ),
            json!({ "os": info.os, "arch": info.arch, "open_tasks": open_tasks }),
        ),
        Err(_) => (
            "System glance".to_string(),
            format!("{} open tasks", open_tasks),
            json!({ "open_tasks": open_tasks }),
        ),
    }
}

fn format_due(timestamp: i64) -> String {
    chrono::DateTime::from_timestamp(timestamp, 0)
        .map(|date| date.format("%b %d %H:%M").to_string())
        .unwrap_or_else(|| "unknown time".to_string())
}

pub fn pause(state: &Arc<Mutex<SchedulerState>>, paused: bool) -> Result<(), AppError> {
    let mut guard = state
        .lock()
        .map_err(|_| AppError::InvalidInput("scheduler lock poisoned".into()))?;
    guard.paused = paused;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_pulse_modules() {
        let state = Arc::new(Mutex::new(SchedulerState::default()));
        let indexes = (0..MODULES.len() * 2)
            .map(|_| next_index(&state))
            .collect::<Vec<_>>();
        assert_eq!(indexes, vec![0, 1, 2, 3, 0, 1, 2, 3]);
    }

    #[test]
    fn formats_due_timestamp() {
        assert_eq!(format_due(0), "Jan 01 00:00");
    }

    #[test]
    fn prevents_overlapping_agent_runs_for_one_task() {
        let state = Arc::new(Mutex::new(SchedulerState::default()));
        assert!(claim_agent_task(&state, "task-1"));
        assert!(!claim_agent_task(&state, "task-1"));
        assert!(claim_agent_task(&state, "task-2"));
        release_agent_task(&state, "task-1");
        assert!(claim_agent_task(&state, "task-1"));
    }
}
