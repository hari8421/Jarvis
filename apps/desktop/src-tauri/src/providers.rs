use std::time::Instant;

use reqwest::Client;
use serde_json::{json, Value};
use tokio::sync::RwLock;

use crate::error::AppError;
use crate::models::{ChatMessage, ProviderInfo, ProviderKind, Settings};

const CACHE_TTL_SECS: u64 = 30;
const PROBE_TIMEOUT_SECS: u64 = 5;
const COMPLETION_TIMEOUT_SECS: u64 = 300;
const COMPLETION_MAX_TOKENS: u64 = 3072;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

#[derive(Debug, Clone, Default)]
pub struct Completion {
    pub content: String,
    pub tool_calls: Vec<ToolCall>,
}

pub struct ProviderCache {
    /// Short timeout for model discovery so an offline runner fails fast.
    client: Client,
    /// Long timeout for generation; reasoning models can think for minutes.
    completion_client: Client,
    detected: RwLock<Option<(Instant, Vec<ProviderInfo>)>>,
}

impl ProviderCache {
    pub fn new() -> Self {
        Self {
            client: Client::builder()
                .timeout(std::time::Duration::from_secs(PROBE_TIMEOUT_SECS))
                .build()
                .unwrap_or_else(|_| Client::new()),
            completion_client: Client::builder()
                .timeout(std::time::Duration::from_secs(COMPLETION_TIMEOUT_SECS))
                .build()
                .unwrap_or_else(|_| Client::new()),
            detected: RwLock::new(None),
        }
    }

    pub async fn detect(&self, settings: &Settings) -> Vec<ProviderInfo> {
        if let Some((at, info)) = self.detected.read().await.as_ref() {
            if at.elapsed().as_secs() < CACHE_TTL_SECS {
                return info.clone();
            }
        }

        let mut found = Vec::new();
        if let Some(info) = probe_ollama(&self.client, &settings.ollama_base_url).await {
            found.push(info);
        }
        if let Some(info) = probe_lm_studio(&self.client, &settings.lm_studio_base_url).await {
            found.push(info);
        }
        if found.is_empty() {
            found.push(ProviderInfo {
                kind: ProviderKind::Ollama.as_str().to_string(),
                name: "Ollama (offline)".to_string(),
                base_url: settings.ollama_base_url.clone(),
                models: Vec::new(),
                loaded_model: None,
            });
        }

        *self.detected.write().await = Some((Instant::now(), found.clone()));
        found
    }

    pub async fn list_models(&self, settings: &Settings) -> Result<Vec<ProviderInfo>, AppError> {
        let kind = ProviderKind::parse(&settings.provider);
        match kind {
            ProviderKind::Auto => Ok(self.detect(settings).await),
            ProviderKind::Ollama => {
                let mut info = probe_ollama(&self.client, &settings.ollama_base_url)
                    .await
                    .unwrap_or(ProviderInfo {
                        kind: "ollama".to_string(),
                        name: "Ollama (offline)".to_string(),
                        base_url: settings.ollama_base_url.clone(),
                        models: Vec::new(),
                        loaded_model: None,
                    });
                info.kind = "ollama".to_string();
                Ok(vec![info])
            }
            ProviderKind::LmStudio => {
                let mut info = probe_lm_studio(&self.client, &settings.lm_studio_base_url)
                    .await
                    .unwrap_or(ProviderInfo {
                        kind: "lm_studio".to_string(),
                        name: "LM Studio (offline)".to_string(),
                        base_url: settings.lm_studio_base_url.clone(),
                        models: Vec::new(),
                        loaded_model: None,
                    });
                info.kind = "lm_studio".to_string();
                Ok(vec![info])
            }
        }
    }

    pub async fn resolve(&self, settings: &Settings) -> Result<ProviderInfo, AppError> {
        let kind = ProviderKind::parse(&settings.provider);
        if kind != ProviderKind::Auto {
            return self
                .list_models(settings)
                .await?
                .into_iter()
                .next()
                .ok_or_else(|| AppError::Provider("no provider information available".into()));
        }

        let providers = self.detect(settings).await;
        // Prefer whatever model is currently loaded in a local runtime. In LM Studio
        // this is the model the user has open, even when other models are downloaded.
        if let Some(provider) = providers.iter().find(|p| p.loaded_model.is_some()).cloned() {
            return Ok(provider);
        }
        if let Some(provider) = providers
            .iter()
            .find(|p| p.kind == ProviderKind::Ollama.as_str() && !p.models.is_empty())
            .cloned()
        {
            return Ok(provider);
        }
        if let Some(provider) = providers
            .iter()
            .find(|p| p.kind == ProviderKind::LmStudio.as_str() && !p.models.is_empty())
            .cloned()
        {
            return Ok(provider);
        }
        if let Some(provider) = providers
            .iter()
            .find(|p| p.kind == ProviderKind::Ollama.as_str())
            .cloned()
        {
            return Ok(provider);
        }
        providers
            .into_iter()
            .next()
            .ok_or_else(|| AppError::Provider("no local model provider detected".into()))
    }

    pub async fn chat(
        &self,
        _settings: &Settings,
        provider: &ProviderInfo,
        messages: &[ChatMessage],
        tool_specs: Option<&[Value]>,
        model_override: Option<&str>,
    ) -> Result<Completion, AppError> {
        let model = match model_override {
            Some(model) if !model.is_empty() => model.to_string(),
            _ => provider
                .models
                .first()
                .cloned()
                .ok_or_else(|| AppError::Provider(format!("{} has no loaded models", provider.name)))?,
        };
        match provider.kind.as_str() {
            "ollama" => {
                let mut ollama_messages: Vec<Value> = messages
                    .iter()
                    .map(|m| json!({ "role": m.role, "content": m.content }))
                    .collect();
                let mut tools_json = None;
                if let Some(specs) = tool_specs {
                    let tools: Vec<Value> = specs
                        .iter()
                        .map(|spec| {
                            json!({
                                "type": "function",
                                "function": {
                                    "name": spec["name"],
                                    "description": spec["description"],
                                    "parameters": spec["parameters"],
                                }
                            })
                        })
                        .collect();
                    ollama_messages.push(json!({
                        "role": "system",
                        "content": format!(
                            "You may call tools. Available tools: {}. Respond with a normal message when done.",
                            serde_json::to_string(&tools).unwrap_or_default()
                        )
                    }));
                    tools_json = Some(tools);
                }
                let mut body = json!({
                    "model": model,
                    "messages": ollama_messages,
                    "stream": false,
                });
                if let Some(tools) = tools_json {
                    body["tools"] = json!(tools);
                }
                let response = self
                    .completion_client
                    .post(format!("{}/api/chat", trim_url(&provider.base_url)))
                    .json(&body)
                    .send()
                    .await
                    .map_err(completion_error)?;
                let value: Value = response
                    .error_for_status()
                    .map_err(completion_error)?
                    .json()
                    .await
                    .map_err(completion_error)?;
                let content = value["message"]["content"]
                    .as_str()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let mut tool_calls = Vec::new();
                if let Some(calls) = value["message"]["tool_calls"].as_array() {
                    for call in calls {
                        let name = call["function"]["name"]
                            .as_str()
                            .or_else(|| call["name"].as_str())
                            .unwrap_or("")
                            .to_string();
                        if name.is_empty() {
                            continue;
                        }
                        let raw_args = match call["function"]["arguments"].as_str() {
                            Some(text) => Value::String(text.to_string()),
                            None => match call["arguments"].as_str() {
                                Some(text) => Value::String(text.to_string()),
                                None => {
                                    let arguments = call["function"]["arguments"].clone();
                                    if arguments.is_null() {
                                        call["arguments"].clone()
                                    } else {
                                        arguments
                                    }
                                }
                            },
                        };
                        let arguments = parse_arguments(&raw_args);
                        let id = match call["id"].as_str() {
                            Some(id) if !id.is_empty() => id.to_string(),
                            _ => uuid::Uuid::new_v4().to_string(),
                        };
                        tool_calls.push(ToolCall { id, name, arguments });
                    }
                }
                Ok(Completion { content, tool_calls })
            }
            "lm_studio" | _ => {
                let mut openai_messages: Vec<Value> = messages
                    .iter()
                    .map(|m| json!({ "role": m.role, "content": m.content }))
                    .collect();
                let mut tools_json = None;
                if let Some(specs) = tool_specs {
                    let tools: Vec<Value> = specs
                        .iter()
                        .map(|spec| {
                            json!({
                                "type": "function",
                                "function": {
                                    "name": spec["name"],
                                    "description": spec["description"],
                                    "parameters": spec["parameters"],
                                }
                            })
                        })
                        .collect();
                    openai_messages.push(json!({
                        "role": "system",
                        "content": format!(
                            "You may call tools via the function-calling API when available. Tools: {}.",
                            serde_json::to_string(&tools).unwrap_or_default()
                        )
                    }));
                    tools_json = Some(tools);
                }
                let mut body = json!({
                    "model": model,
                    "messages": openai_messages.clone(),
                    "temperature": 0.7,
                    "max_tokens": COMPLETION_MAX_TOKENS,
                });
                if let Some(tools) = tools_json {
                    body["tools"] = json!(tools);
                    body["tool_choice"] = json!("auto");
                }
                let url = format!("{}/v1/chat/completions", trim_url(&provider.base_url));
                let mut response = self
                    .completion_client
                    .post(&url)
                    .json(&body)
                    .send()
                    .await
                    .map_err(completion_error)?;
                if !response.status().is_success() {
                    if let Some(loaded) = provider.loaded_model.as_deref() {
                        if loaded != model {
                            body["model"] = json!(loaded);
                            response = self
                                .completion_client
                                .post(&url)
                                .json(&body)
                                .send()
                                .await
                                .map_err(completion_error)?;
                        }
                    }
                }
                let value: Value = response
                    .error_for_status()
                    .map_err(completion_error)?
                    .json()
                    .await
                    .map_err(completion_error)?;
                let message = &value["choices"][0]["message"];
                let mut content = message["content"].as_str().unwrap_or("").trim().to_string();
                let reasoning = message["reasoning_content"]
                    .as_str()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let mut tool_calls = Vec::new();
                if let Some(calls) = message["tool_calls"].as_array() {
                    for call in calls {
                        let name = call["function"]["name"].as_str().unwrap_or("").to_string();
                        if name.is_empty() {
                            continue;
                        }
                        tool_calls.push(ToolCall {
                            id: call["id"]
                                .as_str()
                                .unwrap_or("")
                                .to_string(),
                            name,
                            arguments: parse_arguments_str(
                                call["function"]["arguments"].as_str().unwrap_or("{}"),
                            ),
                        });
                    }
                }
                if content.is_empty() && tool_calls.is_empty() {
                    content = if reasoning.is_empty() {
                        "The local model returned an empty response. Try again or switch models."
                            .to_string()
                    } else {
                        self.final_answer(&provider.base_url, &model, &openai_messages, &reasoning)
                            .await
                    };
                }
                Ok(Completion { content, tool_calls })
            }
        }
    }

    /// Some reasoning models spend their whole response budget on
    /// `reasoning_content` and leave `content` empty. Ask for the final answer
    /// explicitly before falling back to a cleaned version of the reasoning.
    async fn final_answer(
        &self,
        base_url: &str,
        model: &str,
        messages: &[Value],
        reasoning: &str,
    ) -> String {
        let mut retry_messages = messages.to_vec();
        retry_messages.push(json!({ "role": "assistant", "content": reasoning }));
        retry_messages.push(json!({
            "role": "user",
            "content": "That was internal reasoning only. Reply now with the final answer for the user. Be concise and complete; do not call tools or explain your reasoning."
        }));
        let body = json!({
            "model": model,
            "messages": retry_messages,
            "temperature": 0.3,
            "max_tokens": 1024,
            "stream": false,
        });
        let url = format!("{}/v1/chat/completions", trim_url(base_url));
        let response = match self
            .completion_client
            .post(&url)
            .json(&body)
            .send()
            .await
            .and_then(|response| response.error_for_status())
        {
            Ok(response) => response,
            Err(_) => return reasoning_fallback(reasoning),
        };
        match response.json::<Value>().await {
            Ok(value) => {
                let answer = value["choices"][0]["message"]["content"]
                    .as_str()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if answer.is_empty() {
                    reasoning_fallback(reasoning)
                } else {
                    answer
                }
            }
            Err(_) => reasoning_fallback(reasoning),
        }
    }
}

fn completion_error(error: reqwest::Error) -> AppError {
    if error.is_timeout() {
        AppError::Provider(
            "The local model took too long to answer. JARVIS kept the request open for five minutes; check that Ollama/LM Studio is still running, or try a smaller model.".into(),
        )
    } else {
        AppError::Http(error)
    }
}

fn reasoning_fallback(reasoning: &str) -> String {
    let useful: Vec<&str> = reasoning
        .lines()
        .map(str::trim)
        .filter(|line| line.len() > 2)
        .filter(|line| {
            let lower = line.to_ascii_lowercase();
            !lower.starts_with("we need")
                && !lower.starts_with("need ")
                && !lower.starts_with("must ")
                && !lower.starts_with("user ")
                && !lower.starts_with("we should")
                && !lower.starts_with("could ")
                && !lower.starts_with("maybe ")
        })
        .rev()
        .take(12)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if useful.is_empty() {
        return "The model returned only internal reasoning and no final answer. Try again or switch models.".to_string();
    }
    format!(
        "{}\n\n(Recovered from the model's reasoning after it produced no final text.)",
        useful.join("\n")
    )
}

fn parse_arguments(value: &Value) -> Value {
    match value {
        Value::String(text) => parse_arguments_str(text),
        other => other.clone(),
    }
}

fn parse_arguments_str(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|_| json!({}))
}

fn trim_url(url: &str) -> &str {
    url.trim_end_matches('/')
}

async fn probe_ollama(client: &Client, base_url: &str) -> Option<ProviderInfo> {
    let url = format!("{}/api/tags", trim_url(base_url));
    let response = client.get(url).send().await.ok()?.error_for_status().ok()?;
    let body: Value = response.json().await.ok()?;
    let models = body["models"]
        .as_array()
        .map(|entries| {
            entries
                .iter()
                .filter_map(|entry| entry["name"].as_str().map(str::to_string))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Some(ProviderInfo {
        kind: "ollama".to_string(),
        name: "Ollama".to_string(),
        base_url: base_url.to_string(),
        models,
        loaded_model: None,
    })
}

async fn probe_lm_studio(client: &Client, base_url: &str) -> Option<ProviderInfo> {
    let url = format!("{}/v1/models", trim_url(base_url));
    let response = client.get(url).send().await.ok()?.error_for_status().ok()?;
    let body: Value = response.json().await.ok()?;
    let mut models = body["data"]
        .as_array()
        .map(|entries| {
            entries
                .iter()
                .filter_map(|entry| entry["id"].as_str().map(str::to_string))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let loaded_model = loaded_model_id(client, base_url).await;
    if let Some(loaded) = &loaded_model {
        models.retain(|model| model != loaded);
        models.insert(0, loaded.clone());
    }
    Some(ProviderInfo {
        kind: "lm_studio".to_string(),
        name: "LM Studio".to_string(),
        base_url: base_url.to_string(),
        models,
        loaded_model,
    })
}

/// LM Studio's OpenAI-compatible `/v1/models` lists every downloaded model, so
/// use its native endpoint to find the one that is actually loaded in memory.
async fn loaded_model_id(client: &Client, base_url: &str) -> Option<String> {
    let response = client
        .get(format!("{}/api/v1/models", trim_url(base_url)))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    let body: Value = response.json().await.ok()?;
    body["models"]
        .as_array()?
        .iter()
        .find(|model| {
            model["loaded_instances"]
                .as_array()
                .map(|instances| !instances.is_empty())
                .unwrap_or(false)
        })?
        .get("key")?
        .as_str()
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::reasoning_fallback;

    #[test]
    fn reasoning_fallback_keeps_answers_and_drops_internal_notes() {
        let reasoning = "We need answer user. We have sources.\n- Siemens Energy India: ICICI Direct buy.\n- ZF Commercial Vehicles: TOI pick.\nCould say I can't guarantee best picks.";
        let fallback = reasoning_fallback(reasoning);
        assert!(fallback.contains("Siemens Energy India"));
        assert!(fallback.contains("ZF Commercial Vehicles"));
        assert!(!fallback.contains("We need answer user"));
        assert!(fallback.contains("Recovered from"));
    }
}
