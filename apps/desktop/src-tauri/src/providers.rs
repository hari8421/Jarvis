use std::time::Instant;

use reqwest::Client;
use serde_json::{json, Value};
use tokio::sync::RwLock;

use crate::error::AppError;
use crate::models::{ChatMessage, ProviderInfo, ProviderKind, Settings};

const CACHE_TTL_SECS: u64 = 30;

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
    client: Client,
    detected: RwLock<Option<(Instant, Vec<ProviderInfo>)>>,
}

impl ProviderCache {
    pub fn new() -> Self {
        Self {
            client: Client::builder()
                .timeout(std::time::Duration::from_secs(30))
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
                    .client
                    .post(format!("{}/api/chat", trim_url(&provider.base_url)))
                    .json(&body)
                    .send()
                    .await?;
                let value: Value = response.error_for_status()?.json().await?;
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
                    "messages": openai_messages,
                    "temperature": 0.7,
                    "max_tokens": 1024,
                });
                if let Some(tools) = tools_json {
                    body["tools"] = json!(tools);
                    body["tool_choice"] = json!("auto");
                }
                let url = format!("{}/v1/chat/completions", trim_url(&provider.base_url));
                let mut response = self.client.post(&url).json(&body).send().await?;
                if !response.status().is_success() {
                    if let Some(loaded) = provider.loaded_model.as_deref() {
                        if loaded != model {
                            body["model"] = json!(loaded);
                            response = self.client.post(&url).json(&body).send().await?;
                        }
                    }
                }
                let value: Value = response.error_for_status()?.json().await?;
                let content = value["choices"][0]["message"]["content"]
                    .as_str()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let mut tool_calls = Vec::new();
                if let Some(calls) = value["choices"][0]["message"]["tool_calls"].as_array() {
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
                Ok(Completion { content, tool_calls })
            }
        }
    }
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
