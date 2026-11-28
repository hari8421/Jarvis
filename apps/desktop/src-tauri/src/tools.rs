use serde_json::{json, Value};
use tauri_plugin_opener::OpenerExt;

use crate::error::AppError;
use crate::{news, scrape, system_info, web_search, weather, Service};

pub const MUTATING_TOOLS: &[&str] = &["add_task", "complete_task", "set_reminder", "open_url"];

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
            "Create a new task. Use recurrence for repeating schedules ('every hour', 'daily', 'monthly', 'yearly', 'every 15 minutes'); due_at/due_in_seconds set a one-off time or the first occurrence. Requires user confirmation.",
            json!({ "type": "object", "properties": { "title": { "type": "string" }, "notes": { "type": "string" }, "due_at": { "type": "integer" }, "due_in_seconds": { "type": "integer" }, "recurrence": { "type": "string" } }, "required": ["title"] }),
        ),
        spec(
            "complete_task",
            "Mark a task as complete. Requires user confirmation.",
            json!({ "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"] }),
        ),
        spec(
            "set_reminder",
            "Create a reminder. Use recurrence for repeating schedules ('every hour', 'weekly', 'monthly', 'yearly', 'every 2 days'); due_at/due_in_seconds set a one-off time or the first occurrence. Requires user confirmation.",
            json!({ "type": "object", "properties": { "message": { "type": "string" }, "due_at": { "type": "integer" }, "due_in_seconds": { "type": "integer" }, "task_id": { "type": "string" }, "recurrence": { "type": "string" } }, "required": ["message"] }),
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

pub fn is_mutating(name: &str) -> bool {
    MUTATING_TOOLS.contains(&name)
}

pub fn summary(name: &str, args: &Value) -> String {
    let string = |key: &str| args[key].as_str().unwrap_or("").to_string();
    let schedule = || {
        let when = if let Some(due_at) = args["due_at"].as_i64() {
            format!(" at {}", crate::models::api::iso(due_at))
        } else if let Some(seconds) = args["due_in_seconds"].as_i64() {
            format!(" in {}s", seconds.max(0))
        } else {
            String::new()
        };
        match recurrence_arg(args) {
            Some(recurrence) => format!("{when} ({recurrence})"),
            None => when,
        }
    };
    match name {
        "add_task" => format!("Add task: {}{}", string("title"), schedule()),
        "complete_task" => format!("Complete task: {}", string("id")),
        "set_reminder" => format!("Set reminder: {}{}", string("message"), schedule()),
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
            let due_at = args["due_at"].as_i64().or_else(|| {
                args["due_in_seconds"]
                    .as_i64()
                    .map(|seconds| crate::models::now_secs() + seconds.max(0))
            });
            let recurrence = recurrence_arg(args);
            Ok(serde_json::to_string(
                &service.store().create_task(
                    title.to_string(),
                    notes,
                    due_at,
                    recurrence.as_deref(),
                )?,
            )?)
        }
        "complete_task" => {
            let id = args["id"]
                .as_str()
                .ok_or_else(|| AppError::InvalidInput("complete_task requires an id".into()))?;
            Ok(serde_json::to_string(&service.store().complete_task(id)?)?)
        }
        "set_reminder" => {
            let message = args["message"]
                .as_str()
                .ok_or_else(|| AppError::InvalidInput("set_reminder requires a message".into()))?;
            let due_at = args["due_at"].as_i64().or_else(|| {
                args["due_in_seconds"]
                    .as_i64()
                    .map(|seconds| crate::models::now_secs() + seconds.max(0))
            });
            let recurrence = recurrence_arg(args);
            if due_at.is_none() && recurrence.is_none() {
                return Err(AppError::InvalidInput(
                    "set_reminder requires due_at, due_in_seconds, or recurrence".into(),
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
        "open_url" => {
            let url = args["url"]
                .as_str()
                .ok_or_else(|| AppError::InvalidInput("open_url requires a url".into()))?;
            service
                .app
                .opener()
                .open_url(url.to_string(), None::<&str>)
                .map_err(|error| AppError::Tool(error.to_string()))?;
            Ok(format!("Opened {url}"))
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
    fn tool_specs_accept_recurrence() {
        let specs = tool_specs();
        for name in ["add_task", "set_reminder"] {
            let spec = specs
                .iter()
                .find(|spec| spec["name"] == name)
                .unwrap_or_else(|| panic!("{name} tool spec"));
            assert!(spec["parameters"]["properties"]["recurrence"].is_object());
        }
    }
}
