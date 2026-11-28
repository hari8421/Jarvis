use serde_json::json;
use tauri::Emitter;

use crate::error::AppError;
use crate::models::{ChatMessage, ChatRequest, ChatResponse};
use crate::{tools, Service};

const MAX_ROUNDS: usize = 4;

pub async fn chat(service: &Service, request: ChatRequest) -> Result<ChatResponse, AppError> {
    let mut settings = service.settings()?;
    if let Some(provider) = request.provider.as_deref() {
        settings.provider = provider.to_string();
    }
    if let Some(model) = request.model.as_deref().filter(|m| !m.trim().is_empty()) {
        settings.model = Some(model.to_string());
    }
    let model = settings.model.clone().filter(|m| !m.trim().is_empty());
    let provider = service.providers.resolve(&settings).await?;
    let specs = tools::tool_specs();
    let resolved_model = model
        .clone()
        .or_else(|| provider.loaded_model.clone())
        .or_else(|| provider.models.first().cloned());

    let mut messages = vec![ChatMessage {
        role: "system".to_string(),
        content: system_prompt(),
    }];
    for message in request.history.into_iter().rev().take(10).collect::<Vec<_>>().into_iter().rev() {
        messages.push(message);
    }

    let pending = service.store().list_pending_actions()?;
    if !pending.is_empty() {
        let summary = pending
            .iter()
            .map(|action| format!("{}: {} ({})", action.id, action.summary, action.tool))
            .collect::<Vec<_>>()
            .join("\n");
        messages.push(ChatMessage {
            role: "system".to_string(),
            content: format!(
                "These actions await user approval. Refer to them by id if relevant:\n{summary}"
            ),
        });
    }
    messages.push(ChatMessage {
        role: "user".to_string(),
        content: request.message,
    });

    for _ in 0..MAX_ROUNDS {
        let completion = service
            .providers
            .chat(
                &settings,
                &provider,
                &messages,
                Some(&specs),
                model.as_deref(),
            )
            .await?;

        if completion.tool_calls.is_empty() {
            let reply = if completion.content.trim().is_empty() {
                "I processed that, but the model returned no text.".to_string()
            } else {
                completion.content
            };
            return Ok(ChatResponse {
                reply,
                pending_actions: Vec::new(),
                provider: provider.name.clone(),
                model: resolved_model.clone(),
            });
        }

        let mut created = Vec::new();
        for call in completion.tool_calls {
            if tools::is_mutating(&call.name) {
                let action = service.store().create_action(
                    &call.name,
                    &call.arguments,
                    &tools::summary(&call.name, &call.arguments),
                )?;
                messages.push(ChatMessage {
                    role: "assistant".to_string(),
                    content: format!("Requested {} (awaiting approval: {})", call.name, action.id),
                });
                created.push(action);
            } else {
                let result = match tools::execute(service, &call.name, &call.arguments).await {
                    Ok(value) => value,
                    Err(error) => json!({ "error": error.to_string() }).to_string(),
                };
                messages.push(ChatMessage {
                    role: "tool".to_string(),
                    content: format!("{} result: {}", call.name, result),
                });
            }
        }

        if !created.is_empty() {
            let _ = service.app.emit("jarvis-actions", &created);
            let reply = if completion.content.trim().is_empty() {
                "I prepared that action. Please approve or deny it below.".to_string()
            } else {
                completion.content
            };
            return Ok(ChatResponse {
                reply,
                pending_actions: created,
                provider: provider.name.clone(),
                model: resolved_model.clone(),
            });
        }

        if completion.content.trim().is_empty() {
            messages.push(ChatMessage {
                role: "system".to_string(),
                content: "Tool results were provided. Use them to answer the user now.".to_string(),
            });
        }
    }

    Ok(ChatResponse {
        reply: "I reached the tool-call limit before finishing. Please try a narrower request."
            .to_string(),
        pending_actions: Vec::new(),
        provider: provider.name.clone(),
        model: resolved_model,
    })
}

fn system_prompt() -> String {
    format!(
        "You are JARVIS, a local-first personal assistant running on the user's desktop. \
         Be concise, direct, and useful. Use the provided tools to read tasks, news, web pages, and system info \
         instead of guessing. Tools that create, change, or open things require explicit user approval; when one is \
         needed, request it and tell the user to approve it. Never invent tool results or claim an action completed \
         before it is approved. Current Unix time is {}. For one-off schedules, compute due_at (Unix seconds) \
         or due_in_seconds for add_task/set_reminder from this timestamp. For repeating schedules such as \
         \"every hour\", \"every 15 minutes\", \"daily\", \"weekly\", \"monthly\", or \"yearly\", pass the user's phrase \
         verbatim in the recurrence argument; JARVIS parses it locally and repeats the schedule automatically. \
         If a repeat also has a specific start time, compute that as due_at as well. Scheduled and repeating \
         tasks and reminders make the avatar walk across the bottom dock when they are due.",
        crate::models::now_secs()
    )
}
