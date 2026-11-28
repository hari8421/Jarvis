use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub fn now_secs() -> i64 {
    Utc::now().timestamp()
}

pub const MAX_TASK_OUTPUT_CHARS: usize = 12_000;

/// Keep scheduled agent output bounded before it reaches SQLite, the UI, and
/// notification bodies.
pub fn truncate_chars(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value.to_string();
    }
    let mut output: String = value.chars().take(max_chars).collect();
    output.push_str("\n\n[truncated]");
    output
}

/// Decide whether a task title is a request for JARVIS to produce an answer
/// rather than a plain checklist item. This is used for new tasks and for a
/// one-time migration of tasks created before agent tasks existed.
pub fn looks_like_agent_prompt(title: &str) -> bool {
    let normalized = title
        .trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if normalized.is_empty() {
        return false;
    }
    if normalized.contains('?') {
        return true;
    }
    const PREFIXES: [&str; 30] = [
        "can you",
        "could you",
        "would you",
        "will you",
        "please ",
        "what ",
        "how ",
        "why ",
        "when ",
        "where ",
        "who ",
        "which ",
        "find ",
        "get me",
        "give me",
        "tell me",
        "show me",
        "research ",
        "summari",
        "compare ",
        "explain ",
        "recommend",
        "suggest ",
        "look up",
        "search for",
        "fetch ",
        "track ",
        "monitor ",
        "analy",
        "calculate",
    ];
    PREFIXES.iter().any(|prefix| normalized.starts_with(prefix))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    Auto,
    Ollama,
    #[serde(rename = "lm_studio")]
    LmStudio,
}

impl ProviderKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ProviderKind::Auto => "auto",
            ProviderKind::Ollama => "ollama",
            ProviderKind::LmStudio => "lm_studio",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value.trim().to_lowercase().as_str() {
            "ollama" => ProviderKind::Ollama,
            "lm_studio" | "lmstudio" => ProviderKind::LmStudio,
            _ => ProviderKind::Auto,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub provider: String,
    pub ollama_base_url: String,
    pub lm_studio_base_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub pulse_seconds: u64,
    pub notifications: bool,
    pub sound_enabled: bool,
    pub autostart: bool,
    pub bridge_port: u16,
    pub bridge_expose_lan: bool,
    /// Required for LAN clients when `bridge_expose_lan` is enabled. It is
    /// generated on first run and can be copied into the Android companion.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bridge_token: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: "auto".to_string(),
            ollama_base_url: "http://127.0.0.1:11434".to_string(),
            lm_studio_base_url: "http://127.0.0.1:1234".to_string(),
            model: None,
            pulse_seconds: 60,
            notifications: true,
            sound_enabled: true,
            autostart: true,
            bridge_port: 17890,
            bridge_expose_lan: false,
            bridge_token: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recurrence: Option<String>,
    pub completed: bool,
    pub created_at: i64,
    pub updated_at: i64,
    /// When true the scheduler runs this task through the read-only agent and
    /// publishes the answer instead of only showing a notification.
    #[serde(default)]
    pub execute: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_run_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_output: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskRun {
    pub task_id: String,
    pub title: String,
    pub output: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub ran_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reminder {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    pub message: String,
    pub due_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recurrence: Option<String>,
    pub fired: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ActionStatus {
    Pending,
    Approved,
    Denied,
    Expired,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingAction {
    pub id: String,
    pub tool: String,
    pub arguments: Value,
    pub summary: String,
    pub status: ActionStatus,
    pub created_at: i64,
    pub expires_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderInfo {
    pub kind: String,
    pub name: String,
    pub base_url: String,
    pub models: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loaded_model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttachmentContext {
    pub name: String,
    pub kind: String,
    pub mime: String,
    pub size: usize,
    pub chars: usize,
    pub truncated: bool,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub message: String,
    #[serde(default)]
    pub history: Vec<ChatMessage>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub attachments: Vec<AttachmentContext>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatResponse {
    pub reply: String,
    #[serde(default)]
    pub pending_actions: Vec<PendingAction>,
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PulseEvent {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub data: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WalkEvent {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_at: Option<i64>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemInfo {
    pub os: String,
    pub arch: String,
    pub hostname: String,
    pub cpu_count: usize,
    pub memory_total_mb: Option<u64>,
    pub app_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrapeResult {
    pub url: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewsItem {
    pub title: String,
    pub url: String,
    pub score: i64,
    pub by: String,
}

/// DTOs matching `packages/contracts/openapi.yaml` exactly.
pub mod api {
    use super::*;
    use chrono::{DateTime, Utc};

    pub fn iso(timestamp: i64) -> String {
        DateTime::<Utc>::from_timestamp(timestamp, 0)
            .map(|date| date.to_rfc3339())
            .unwrap_or_else(|| Utc::now().to_rfc3339())
    }

    pub fn parse_iso(value: &str) -> Option<i64> {
        DateTime::parse_from_rfc3339(value)
            .ok()
            .map(|date| date.timestamp())
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct Health {
        pub status: String,
        pub version: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
    #[serde(rename_all = "snake_case")]
    pub enum ProviderKindDto {
        Auto,
        Ollama,
        LmStudio,
        None,
    }

    impl ProviderKindDto {
        pub fn parse(value: &str) -> Self {
            match value.trim().to_lowercase().as_str() {
                "ollama" => ProviderKindDto::Ollama,
                "lm_studio" | "lmstudio" => ProviderKindDto::LmStudio,
                "none" => ProviderKindDto::None,
                _ => ProviderKindDto::Auto,
            }
        }

        pub fn as_str(&self) -> &'static str {
            match self {
                ProviderKindDto::Auto => "auto",
                ProviderKindDto::Ollama => "ollama",
                ProviderKindDto::LmStudio => "lm_studio",
                ProviderKindDto::None => "none",
            }
        }
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ModelInfo {
        pub id: String,
        pub provider: ProviderKindDto,
        pub name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub size: Option<String>,
        #[serde(default)]
        pub loaded: bool,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ModelsResponse {
        pub provider: ProviderKindDto,
        pub models: Vec<ModelInfo>,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ApiChatRequest {
        pub messages: Vec<ChatMessage>,
        #[serde(default)]
        pub model: Option<String>,
        #[serde(default)]
        pub provider: Option<ProviderKindDto>,
        #[serde(default)]
        pub attachments: Vec<AttachmentContext>,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ActionRequired {
        pub id: String,
        pub tool: String,
        pub description: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ApiChatResponse {
        pub message: ChatMessage,
        pub action_required: Option<ActionRequired>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub model: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub provider: Option<String>,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ApiTask {
        pub id: String,
        pub title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub notes: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub due_at: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub recurrence: Option<String>,
        pub completed: bool,
        pub created_at: String,
        #[serde(default)]
        pub execute: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub last_run_at: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub last_output: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub last_error: Option<String>,
    }

    impl From<&Task> for ApiTask {
        fn from(task: &Task) -> Self {
            Self {
                id: task.id.clone(),
                title: task.title.clone(),
                notes: task.notes.clone(),
                due_at: task.due_at.map(api::iso),
                recurrence: task.recurrence.clone(),
                completed: task.completed,
                created_at: iso(task.created_at),
                execute: task.execute,
                last_run_at: task.last_run_at.map(api::iso),
                last_output: task.last_output.clone(),
                last_error: task.last_error.clone(),
            }
        }
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ApiReminder {
        pub id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub task_id: Option<String>,
        pub title: String,
        pub remind_at: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub recurrence: Option<String>,
        pub delivered: bool,
    }

    impl From<&Reminder> for ApiReminder {
        fn from(reminder: &Reminder) -> Self {
            Self {
                id: reminder.id.clone(),
                task_id: reminder.task_id.clone(),
                title: reminder.message.clone(),
                remind_at: iso(reminder.due_at),
                recurrence: reminder.recurrence.clone(),
                delivered: reminder.fired,
            }
        }
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ApiNewsItem {
        pub title: String,
        pub url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub score: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub age_hours: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub source: Option<String>,
    }

    impl From<&NewsItem> for ApiNewsItem {
        fn from(item: &NewsItem) -> Self {
            Self {
                title: item.title.clone(),
                url: item.url.clone(),
                score: Some(item.score),
                age_hours: None,
                source: if item.by.is_empty() {
                    None
                } else {
                    Some(item.by.clone())
                },
            }
        }
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ApiScrapeResult {
        pub url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub final_url: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub description: Option<String>,
        pub text: String,
        pub truncated: bool,
    }

    impl From<&ScrapeResult> for ApiScrapeResult {
        fn from(result: &ScrapeResult) -> Self {
            Self {
                url: result.url.clone(),
                final_url: None,
                title: None,
                description: None,
                truncated: result.content.contains("[truncated at"),
                text: result.content.clone(),
            }
        }
    }

    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
    #[serde(rename_all = "snake_case")]
    pub enum PulseKind {
        Task,
        Learning,
        News,
        System,
        Idle,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct PulseItem {
        pub kind: PulseKind,
        pub title: String,
        pub body: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub action_label: Option<String>,
    }

    impl From<&PulseEvent> for PulseItem {
        fn from(event: &PulseEvent) -> Self {
            let kind = match event.kind.as_str() {
                "task" => PulseKind::Task,
                "learning" => PulseKind::Learning,
                "news" => PulseKind::News,
                "idle" => PulseKind::Idle,
                _ => PulseKind::System,
            };
            Self {
                kind,
                title: event.title.clone(),
                body: event.body.clone(),
                action_label: None,
            }
        }
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ApiPendingAction {
        pub id: String,
        pub tool: String,
        pub args: Value,
        pub description: String,
        pub expires_at: String,
    }

    impl From<&PendingAction> for ApiPendingAction {
        fn from(action: &PendingAction) -> Self {
            Self {
                id: action.id.clone(),
                tool: action.tool.clone(),
                args: action.arguments.clone(),
                description: action.summary.clone(),
                expires_at: iso(action.expires_at),
            }
        }
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ActionResult {
        pub ok: bool,
        pub message: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct OkResult {
        pub ok: bool,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ApiSystemInfo {
        pub os: String,
        pub arch: String,
        pub hostname: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub memory_mb: Option<u64>,
    }

    impl From<&SystemInfo> for ApiSystemInfo {
        fn from(info: &SystemInfo) -> Self {
            Self {
                os: info.os.clone(),
                arch: info.arch.clone(),
                hostname: info.hostname.clone(),
                memory_mb: info.memory_total_mb,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{looks_like_agent_prompt, truncate_chars};

    #[test]
    fn detects_tasks_that_should_run_the_agent() {
        assert!(looks_like_agent_prompt(
            "can you get me the best stocks to buy in India in every 2 mins"
        ));
        assert!(looks_like_agent_prompt("What is the weather in Mumbai?"));
        assert!(looks_like_agent_prompt("Research the best laptops under 80k"));
        assert!(!looks_like_agent_prompt("Buy milk"));
        assert!(!looks_like_agent_prompt("Remind me to call the dentist"));
    }

    #[test]
    fn truncates_task_output_with_a_marker() {
        let output = truncate_chars("abcdef", 3);
        assert!(output.starts_with("abc"));
        assert!(output.contains("truncated"));
    }
}
