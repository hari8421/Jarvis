use serde_json::{json, Value};
use tauri_plugin_opener::OpenerExt;

use crate::error::AppError;
use crate::schedule::Recurrence;
use crate::{news, scrape, system_info, web_search, weather, Service};

pub const MUTATING_TOOLS: &[&str] = &[
    "add_task",
    "complete_task",
    "delete_task",
    "set_reminder",
    "delete_reminder",
    "open_url",
];

pub fn tool_specs() -> Vec<Value> {
    vec![
        spec(
            "list_tasks",
            "List the user's tasks and their completion state.",
            json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        ),
        spec(
            "get_news",
            "Fetch current top technology headlines from Hacker News.",
            json!({ "type": "object", "properties": { "limit": { "type": "integer", "minimum": 1, "maximum": 20 } } }),
        ),
        spec(
            "web_search",
            "Research the web across DuckDuckGo and Bing. Returns deduplicated titles, source domains, URLs, snippets, and readable highlights fetched from the top pages. Use this before answering questions about recent events, facts you are unsure about, prices, documentation, or anything the user asks you to look up.",
            json!({ "type": "object", "properties": { "query": { "type": "string" }, "limit": { "type": "integer", "minimum": 1, "maximum": 8 } }, "required": ["query"] }),
        ),
        spec(
            "get_weather",
            "Get current weather and today's outlook for a city. Use this for weather, temperature, forecast, rain, or climate questions instead of web_search.",
            json!({ "type": "object", "properties": { "city": { "type": "string" }, "units": { "type": "string", "enum": ["metric", "imperial"] } }, "required": ["city"] }),
        ),
        spec(
            "scrape_url",
            "Fetch an http(s) page and return its source URL, title, publication date, description, reading length, and clean readable article text (capped at 12000 characters). Prefer this over short snippets when the user wants details from a page.",
            json!({ "type": "object", "properties": { "url": { "type": "string" } }, "required": ["url"] }),
        ),
        spec(
            "system_info",
            "Read local operating system, architecture, CPU and memory information.",
            json!({ "type": "object", "properties": {} }),
        ),
        spec(
            "add_task",
            "Create a new task. Set execute=true when the user wants JARVIS to actually perform, research, or answer the task when it is due; the result is posted to chat and the task list. Use execute=false for a plain checklist item. Use recurrence for repeating schedules ('every hour', 'daily', 'monthly', 'yearly', 'every 2 minutes'). For one-off timing use due_at (Unix seconds), due_in_seconds, due_in_minutes, or when ('in 5 minutes' or an RFC 3339 timestamp). A phrase like 'in 5 minutes' is one-off and must not be put in recurrence. Requires user confirmation.",
            json!({ "type": "object", "properties": { "title": { "type": "string" }, "notes": { "type": "string" }, "execute": { "type": "boolean" }, "due_at": { "type": "integer" }, "due_in_seconds": { "type": "integer" }, "due_in_minutes": { "type": "integer" }, "when": { "type": "string" }, "recurrence": { "type": "string" } }, "required": ["title"] }),
        ),
        spec(
            "complete_task",
            "Mark a task as complete. Requires user confirmation.",
            json!({ "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"] }),
        ),
        spec(
            "delete_task",
            "Permanently delete a task by id, whether it is open or completed. Reminders attached to it are deleted too. Requires user confirmation.",
            json!({ "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"] }),
        ),
        spec(
            "list_reminders",
            "List the user's reminders and their delivered state.",
            json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        ),
        spec(
            "set_reminder",
            "Create a notification-only reminder. Use recurrence for repeating schedules ('every hour', 'weekly', 'monthly', 'yearly', 'every 2 days', 'every minute'). For one-off timing use due_at, due_in_seconds, due_in_minutes, or when ('in 5 minutes'). A phrase like 'in 5 minutes' is one-off and must not be put in recurrence. If the user wants JARVIS to produce an answer or research output when it fires, use add_task with execute=true instead. Requires user confirmation.",
            json!({ "type": "object", "properties": { "message": { "type": "string" }, "due_at": { "type": "integer" }, "due_in_seconds": { "type": "integer" }, "due_in_minutes": { "type": "integer" }, "when": { "type": "string" }, "task_id": { "type": "string" }, "recurrence": { "type": "string" } }, "required": ["message"] }),
        ),
        spec(
            "delete_reminder",
            "Permanently delete a reminder by id, whether it is scheduled or already delivered. Requires user confirmation.",
            json!({ "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"] }),
        ),
        spec(
            "open_url",
            "Open a URL in the default browser. Requires user confirmation.",
            json!({ "type": "object", "properties": { "url": { "type": "string" } }, "required": ["url"] }),
        ),
    ]
}

fn spec(name: &str, description: &str, parameters: Value) -> Value {
    json!({ "name": name, "description": description, "parameters": parameters })
}

/// Scheduled agent runs must never create, change, delete, or open anything.
/// Filtering the specs is the first layer; `agent.rs` also rejects mutating
/// calls that a model invents anyway.
pub fn read_only_specs() -> Vec<Value> {
    tool_specs()
        .into_iter()
        .filter(|spec| {
            spec["name"]
                .as_str()
                .map(|name| !is_mutating(name))
                .unwrap_or(false)
        })
        .collect()
}

/// Accept the documented `recurrence` string, with a couple of tolerant aliases
/// for models that prefer `repeat` or `schedule`.
fn recurrence_arg(args: &Value) -> Option<String> {
    ["recurrence", "repeat", "schedule"]
        .iter()
        .find_map(|key| args[*key].as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn number_arg(args: &Value, key: &str) -> Option<i64> {
    let value = args.get(key)?;
    value
        .as_i64()
        .or_else(|| value.as_u64().and_then(|number| i64::try_from(number).ok()))
        .or_else(|| value.as_f64().map(|number| number.round() as i64))
        .or_else(|| {
            value
                .as_str()
                .and_then(|text| text.trim().replace(',', "").parse::<i64>().ok())
        })
}

/// Resolve the scheduling arguments from all the shapes local models emit.
/// Relative one-off phrases are converted to `due_at` so they cannot be
/// mistaken for recurrence rules.
fn schedule_args(args: &Value) -> Result<(Option<i64>, Option<String>), AppError> {
    let now = crate::models::now_secs();
    let mut due_at = number_arg(args, "due_at");
    if due_at.is_none() {
        due_at = number_arg(args, "due_in_seconds").map(|seconds| now + seconds.max(0));
    }
    if due_at.is_none() {
        due_at = number_arg(args, "due_in_minutes").map(|minutes| now + minutes.max(0) * 60);
    }
    if due_at.is_none() {
        for key in ["when", "delay", "time"] {
            let Some(text) = args[key].as_str() else { continue };
            if let Some(seconds) =
                Recurrence::parse_delay_seconds(text).map_err(AppError::InvalidInput)?
            {
                due_at = Some(now + seconds);
                break;
            }
            if let Ok(date) = chrono::DateTime::parse_from_rfc3339(text.trim()) {
                due_at = Some(date.timestamp());
                break;
            }
        }
    }

    let mut recurrence = recurrence_arg(args);
    if let Some(text) = recurrence.as_deref() {
        if let Some(seconds) =
            Recurrence::parse_delay_seconds(text).map_err(AppError::InvalidInput)?
        {
            // Keep an explicit due time if the model supplied both shapes.
            if due_at.is_none() {
                due_at = Some(now + seconds);
            }
            recurrence = None;
        }
    }
    Ok((due_at, recurrence))
}

pub fn is_mutating(name: &str) -> bool {
    MUTATING_TOOLS.contains(&name)
}

pub fn summary(name: &str, args: &Value) -> String {
    let string = |key: &str| args[key].as_str().unwrap_or("").to_string();
    let schedule = || {
        let when = if let Some(due_at) = number_arg(args, "due_at") {
            format!(" at {}", crate::models::api::iso(due_at))
        } else if let Some(minutes) = number_arg(args, "due_in_minutes") {
            format!(" in {}m", minutes.max(0))
        } else if let Some(seconds) = number_arg(args, "due_in_seconds") {
            format!(" in {}s", seconds.max(0))
        } else if let Some(text) = args["when"].as_str() {
            format!(" ({text})")
        } else {
            String::new()
        };
        let recurrence = recurrence_arg(args).filter(|text| {
            Recurrence::parse_delay_seconds(text)
                .unwrap_or(None)
                .is_none()
        });
        match recurrence {
            Some(recurrence) => format!("{when} ({recurrence})"),
            None => when,
        }
    };
    match name {
        "add_task" => {
            let title = string("title");
            let agent = args["execute"]
                .as_bool()
                .or_else(|| args["agent"].as_bool())
                .unwrap_or_else(|| crate::models::looks_like_agent_prompt(&title));
            format!(
                "Add {}task: {}{}",
                if agent { "agent " } else { "" },
                title,
                schedule()
            )
        }
        "complete_task" => format!("Complete task: {}", string("id")),
        "delete_task" => format!("Delete task: {}", string("id")),
        "list_reminders" => "List reminders".to_string(),
        "set_reminder" => format!("Set reminder: {}{}", string("message"), schedule()),
        "delete_reminder" => format!("Delete reminder: {}", string("id")),
        "open_url" => format!("Open URL: {}", string("url")),
        _ => format!("Run {name}"),
    }
}

pub async fn execute(service: &Service, name: &str, args: &Value) -> Result<String, AppError> {
    match name {
        "list_tasks" => {
            let tasks = service.store().list_tasks()?;
            Ok(serde_json::to_string_pretty(&tasks)?)
        }
        "list_reminders" => {
            let reminders = service.store().list_reminders()?;
            Ok(serde_json::to_string_pretty(&reminders)?)
        }
        "get_news" => {
            let limit = args["limit"].as_u64().unwrap_or(5) as usize;
            Ok(news::top_headlines(limit).await)
        }
        "get_weather" => {
            let city = args["city"]
                .as_str()
                .ok_or_else(|| AppError::InvalidInput("get_weather requires a city".into()))?;
            let units = args["units"].as_str().unwrap_or("metric");
            weather::lookup(city, units).await
        }
        "web_search" => {
            let query = args["query"]
                .as_str()
                .ok_or_else(|| AppError::InvalidInput("web_search requires a query".into()))?;
            let limit = args["limit"].as_u64().unwrap_or(5) as usize;
            web_search::search(query, limit).await
        }
        "scrape_url" => {
            let url = args["url"]
                .as_str()
                .ok_or_else(|| AppError::InvalidInput("scrape_url requires a url".into()))?;
            Ok(scrape::fetch_document(url, scrape::MAX_CHARS)
                .await?
                .format())
        }
        "system_info" => Ok(serde_json::to_string_pretty(&system_info::get_system_info()?)?),
        "add_task" => {
            let title = args["title"]
                .as_str()
                .ok_or_else(|| AppError::InvalidInput("add_task requires a title".into()))?;
            let notes = args["notes"].as_str().map(str::to_string);
            let (due_at, recurrence) = schedule_args(args)?;
            let execute = args["execute"]
                .as_bool()
                .or_else(|| args["agent"].as_bool())
                .unwrap_or_else(|| crate::models::looks_like_agent_prompt(title));
            Ok(serde_json::to_string(
                &service.store().create_task(
                    title.to_string(),
                    notes,
                    due_at,
                    recurrence.as_deref(),
                    execute,
                )?,
            )?)
        }
        "complete_task" => {
            let id = args["id"]
                .as_str()
                .ok_or_else(|| AppError::InvalidInput("complete_task requires an id".into()))?;
            Ok(serde_json::to_string(&service.store().complete_task(id)?)?)
        }
        "delete_task" => {
            let id = args["id"]
                .as_str()
                .ok_or_else(|| AppError::InvalidInput("delete_task requires an id".into()))?;
            if !service.store().delete_task(id)? {
                return Err(AppError::NotFound(format!("task {id} not found")));
            }
            Ok(json!({ "deleted": true, "id": id }).to_string())
        }
        "set_reminder" => {
            let message = args["message"]
                .as_str()
                .ok_or_else(|| AppError::InvalidInput("set_reminder requires a message".into()))?;
            let (due_at, recurrence) = schedule_args(args)?;
            if due_at.is_none() && recurrence.is_none() {
                return Err(AppError::InvalidInput(
                    "set_reminder requires due_at, due_in_seconds, due_in_minutes, when, or recurrence".into(),
                ));
            }
            let task_id = args["task_id"].as_str().map(str::to_string);
            Ok(serde_json::to_string(
                &service.store().create_reminder(
                    message.to_string(),
                    due_at,
                    task_id,
                    recurrence.as_deref(),
                )?,
            )?)
        }
        "delete_reminder" => {
            let id = args["id"]
                .as_str()
                .ok_or_else(|| AppError::InvalidInput("delete_reminder requires an id".into()))?;
            if !service.store().delete_reminder(id)? {
                return Err(AppError::NotFound(format!("reminder {id} not found")));
            }
            Ok(json!({ "deleted": true, "id": id }).to_string())
        }
        "open_url" => {
            let url = args["url"]
                .as_str()
                .ok_or_else(|| AppError::InvalidInput("open_url requires a url".into()))?;
            // Opening a file:// or custom-scheme URL from a model response is
            // not safe. Only ordinary web links are allowed.
            let parsed = reqwest::Url::parse(url.trim()).map_err(|error| {
                AppError::InvalidInput(format!("open_url requires a valid URL: {error}"))
            })?;
            if !matches!(parsed.scheme(), "http" | "https") {
                return Err(AppError::InvalidInput(
                    "open_url only supports http:// and https:// URLs".into(),
                ));
            }
            if parsed.host_str().is_none() || !parsed.username().is_empty() {
                return Err(AppError::InvalidInput(
                    "open_url requires a normal web URL without embedded credentials".into(),
                ));
            }
            service
                .app
                .opener()
                .open_url(parsed.to_string(), None::<&str>)
                .map_err(|error| AppError::Tool(error.to_string()))?;
            Ok(format!("Opened {parsed}"))
        }
        other => Err(AppError::Tool(format!("unknown tool: {other}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summaries_include_schedules() {
        assert!(summary("add_task", &json!({ "title": "Review", "due_at": 0 })).contains(" at "));
        assert!(
            summary("set_reminder", &json!({ "message": "Check", "due_in_seconds": 60 }))
                .contains(" in 60s")
        );
        assert!(summary(
            "set_reminder",
            &json!({ "message": "Water", "recurrence": "every hour" })
        )
        .contains("(every hour)"));
        assert!(!summary(
            "set_reminder",
            &json!({ "message": "Water", "recurrence": "in 5 minutes" })
        )
        .contains("(in 5 minutes)"));
    }

    #[test]
    fn tool_specs_expose_weather() {
        let spec = tool_specs()
            .into_iter()
            .find(|spec| spec["name"] == "get_weather")
            .expect("get_weather spec");
        assert!(spec["parameters"]["properties"]["city"].is_object());
        assert!(!is_mutating("get_weather"));
    }

    #[test]
    fn tool_specs_expose_web_search() {
        let spec = tool_specs()
            .into_iter()
            .find(|spec| spec["name"] == "web_search")
            .expect("web_search spec");
        assert!(spec["parameters"]["properties"]["query"].is_object());
        assert!(!is_mutating("web_search"));
    }

    #[test]
    fn read_only_specs_exclude_every_mutating_tool() {
        let specs = read_only_specs();
        assert!(specs.iter().any(|spec| spec["name"] == "web_search"));
        for name in MUTATING_TOOLS {
            assert!(
                !specs.iter().any(|spec| spec["name"] == *name),
                "{name} must not be exposed to a scheduled agent"
            );
        }
    }

    #[test]
    fn add_task_spec_can_mark_agent_tasks() {
        let spec = tool_specs()
            .into_iter()
            .find(|spec| spec["name"] == "add_task")
            .expect("add_task spec");
        assert_eq!(
            spec["parameters"]["properties"]["execute"]["type"],
            "boolean"
        );
        assert!(summary(
            "add_task",
            &json!({ "title": "can you research stocks", "execute": true })
        )
        .contains("agent task"));
        assert!(summary(
            "add_task",
            &json!({ "title": "can you research stocks", "agent": true })
        )
        .contains("agent task"));
    }

    #[test]
    fn tool_specs_expose_deletion() {
        let specs = tool_specs();
        for name in ["delete_task", "delete_reminder"] {
            let spec = specs
                .iter()
                .find(|spec| spec["name"] == name)
                .unwrap_or_else(|| panic!("{name} tool spec"));
            assert!(spec["parameters"]["properties"]["id"].is_object());
            assert!(is_mutating(name));
        }
        let reminders = specs
            .iter()
            .find(|spec| spec["name"] == "list_reminders")
            .expect("list_reminders tool spec");
        assert!(!is_mutating("list_reminders"));
        assert_eq!(reminders["name"], "list_reminders");

        assert!(summary("delete_task", &json!({ "id": "task-1" })).contains("task-1"));
        assert!(
            summary("delete_reminder", &json!({ "id": "reminder-1" })).contains("reminder-1")
        );
    }

    #[test]
    fn tool_specs_accept_recurrence() {
        let specs = tool_specs();
        for name in ["add_task", "set_reminder"] {
            let spec = specs
                .iter()
                .find(|spec| spec["name"] == name)
                .unwrap_or_else(|| panic!("{name} tool spec"));
            assert!(spec["parameters"]["properties"]["recurrence"].is_object());
            assert!(spec["parameters"]["properties"]["due_in_minutes"].is_object());
            assert!(spec["parameters"]["properties"]["when"].is_object());
        }
    }

    #[test]
    fn schedule_args_handle_minutes_and_relative_phrases() {
        let before = crate::models::now_secs();
        let (due, recurrence) = schedule_args(&json!({ "due_in_minutes": "5" })).unwrap();
        let due = due.expect("due time");
        assert!(recurrence.is_none());
        assert!(due >= before + 300 && due <= before + 301);

        let (due, recurrence) =
            schedule_args(&json!({ "recurrence": "in 10 minutes" })).unwrap();
        assert!(due.is_some());
        assert!(recurrence.is_none());

        let explicit = 4_000_000_000_i64;
        let (due, recurrence) = schedule_args(
            &json!({ "due_at": explicit, "recurrence": "in 10 minutes" }),
        )
        .unwrap();
        assert_eq!(due, Some(explicit));
        assert!(recurrence.is_none());

        let (due, recurrence) =
            schedule_args(&json!({ "recurrence": "every 5 minutes" })).unwrap();
        assert!(due.is_none());
        assert_eq!(recurrence.as_deref(), Some("every 5 minutes"));
    }
}
