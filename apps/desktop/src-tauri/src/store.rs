use std::path::PathBuf;

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::AppError;
use crate::models::{now_secs, ActionStatus, PendingAction, Reminder, Settings, Task};

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: PathBuf) -> Result<Self, AppError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS tasks (
               id TEXT PRIMARY KEY,
               title TEXT NOT NULL,
               notes TEXT,
               due_at INTEGER,
               completed INTEGER NOT NULL DEFAULT 0,
               created_at INTEGER NOT NULL,
               updated_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS reminders (
               id TEXT PRIMARY KEY,
               task_id TEXT,
               message TEXT NOT NULL,
               due_at INTEGER NOT NULL,
               fired INTEGER NOT NULL DEFAULT 0,
               created_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS settings (
               key TEXT PRIMARY KEY,
               value TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS pending_actions (
               id TEXT PRIMARY KEY,
               tool TEXT NOT NULL,
               arguments TEXT NOT NULL,
               summary TEXT NOT NULL,
               status TEXT NOT NULL,
               created_at INTEGER NOT NULL,
               expires_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_tasks_created ON tasks(created_at DESC);
             CREATE INDEX IF NOT EXISTS idx_reminders_due ON reminders(due_at);
             CREATE INDEX IF NOT EXISTS idx_actions_status ON pending_actions(status);",
        )?;
        let has_due_at = {
            let mut stmt = conn.prepare("PRAGMA table_info(tasks)")?;
            let names = stmt.query_map([], |row| row.get::<_, String>(1))?;
            names.collect::<Result<Vec<_>, _>>()?.contains(&"due_at".to_string())
        };
        if !has_due_at {
            conn.execute_batch("ALTER TABLE tasks ADD COLUMN due_at INTEGER;")?;
        }
        let has_task_id = {
            let mut stmt = conn.prepare("PRAGMA table_info(reminders)")?;
            let names = stmt.query_map([], |row| row.get::<_, String>(1))?;
            names.collect::<Result<Vec<_>, _>>()?.contains(&"task_id".to_string())
        };
        if !has_task_id {
            conn.execute_batch("ALTER TABLE reminders ADD COLUMN task_id TEXT;")?;
        }
        let store = Self { conn };
        store.seed_settings()?;
        Ok(store)
    }

    fn seed_settings(&self) -> Result<(), AppError> {
        let defaults = Settings::default();
        let entries = [
            ("provider", defaults.provider),
            ("ollama_base_url", defaults.ollama_base_url),
            ("lm_studio_base_url", defaults.lm_studio_base_url),
            ("model", String::new()),
            ("pulse_seconds", defaults.pulse_seconds.to_string()),
            ("notifications", defaults.notifications.to_string()),
            ("autostart", defaults.autostart.to_string()),
            ("bridge_port", defaults.bridge_port.to_string()),
            ("bridge_expose_lan", defaults.bridge_expose_lan.to_string()),
        ];
        for (key, value) in entries {
            self.conn.execute(
                "INSERT OR IGNORE INTO settings (key, value) VALUES (?1, ?2)",
                params![key, value],
            )?;
        }
        Ok(())
    }

    pub fn get_settings(&self) -> Result<Settings, AppError> {
        let mut stmt = self.conn.prepare("SELECT key, value FROM settings")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut map = std::collections::HashMap::new();
        for row in rows {
            let (key, value) = row?;
            map.insert(key, value);
        }
        let raw = |key: &str, fallback: &str| -> String {
            map.get(key).cloned().unwrap_or_else(|| fallback.to_string())
        };
        let parse = |key: &str, fallback: &str| -> String { raw(key, fallback) };
        Ok(Settings {
            provider: parse("provider", "auto"),
            ollama_base_url: parse("ollama_base_url", "http://127.0.0.1:11434"),
            lm_studio_base_url: parse("lm_studio_base_url", "http://127.0.0.1:1234"),
            model: map
                .get("model")
                .filter(|value| !value.is_empty())
                .cloned(),
            pulse_seconds: raw("pulse_seconds", "60").parse().unwrap_or(60),
            notifications: raw("notifications", "true").parse().unwrap_or(true),
            autostart: raw("autostart", "true").parse().unwrap_or(true),
            bridge_port: raw("bridge_port", "17890").parse().unwrap_or(17890),
            bridge_expose_lan: raw("bridge_expose_lan", "false").parse().unwrap_or(false),
        })
    }

    pub fn update_settings(&mut self, settings: &Settings) -> Result<Settings, AppError> {
        let entries = [
            ("provider", settings.provider.clone()),
            ("ollama_base_url", settings.ollama_base_url.clone()),
            ("lm_studio_base_url", settings.lm_studio_base_url.clone()),
            ("model", settings.model.clone().unwrap_or_default()),
            ("pulse_seconds", settings.pulse_seconds.to_string()),
            ("notifications", settings.notifications.to_string()),
            ("autostart", settings.autostart.to_string()),
            ("bridge_port", settings.bridge_port.to_string()),
            ("bridge_expose_lan", settings.bridge_expose_lan.to_string()),
        ];
        let tx = self.conn.transaction()?;
        for (key, value) in entries {
            tx.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )?;
        }
        tx.commit()?;
        self.get_settings()
    }

    fn task_from_row(row: &rusqlite::Row<'_>) -> Result<Task, rusqlite::Error> {
        Ok(Task {
            id: row.get(0)?,
            title: row.get(1)?,
            notes: row.get(2)?,
            due_at: row.get(3)?,
            completed: row.get::<_, i64>(4)? != 0,
            created_at: row.get(5)?,
            updated_at: row.get(6)?,
        })
    }

    pub fn list_tasks(&self) -> Result<Vec<Task>, AppError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, notes, due_at, completed, created_at, updated_at
             FROM tasks ORDER BY completed ASC, created_at DESC",
        )?;
        let rows = stmt.query_map([], Self::task_from_row)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(AppError::from)
    }

    pub fn create_task(
        &self,
        title: String,
        notes: Option<String>,
        due_at: Option<i64>,
    ) -> Result<Task, AppError> {
        let title = title.trim().to_string();
        if title.is_empty() {
            return Err(AppError::InvalidInput("task title is required".into()));
        }
        let task = Task {
            id: uuid::Uuid::new_v4().to_string(),
            title,
            notes,
            due_at,
            completed: false,
            created_at: now_secs(),
            updated_at: now_secs(),
        };
        self.conn.execute(
            "INSERT INTO tasks (id, title, notes, due_at, completed, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6)",
            params![
                task.id,
                task.title,
                task.notes,
                task.due_at,
                task.created_at,
                task.updated_at
            ],
        )?;
        Ok(task)
    }

    pub fn complete_task(&self, id: &str) -> Result<Task, AppError> {
        let updated_at = now_secs();
        let count = self.conn.execute(
            "UPDATE tasks SET completed = 1, updated_at = ?2 WHERE id = ?1",
            params![id, updated_at],
        )?;
        if count == 0 {
            return Err(AppError::NotFound(format!("task {id} not found")));
        }
        self.conn
            .query_row(
                "SELECT id, title, notes, due_at, completed, created_at, updated_at FROM tasks WHERE id = ?1",
                params![id],
                Self::task_from_row,
            )
            .map_err(AppError::from)
    }

    fn reminder_from_row(row: &rusqlite::Row<'_>) -> Result<Reminder, rusqlite::Error> {
        Ok(Reminder {
            id: row.get(0)?,
            task_id: row.get(1)?,
            message: row.get(2)?,
            due_at: row.get(3)?,
            fired: row.get::<_, i64>(4)? != 0,
            created_at: row.get(5)?,
        })
    }

    pub fn list_reminders(&self) -> Result<Vec<Reminder>, AppError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, task_id, message, due_at, fired, created_at FROM reminders
             ORDER BY due_at ASC",
        )?;
        let rows = stmt.query_map([], Self::reminder_from_row)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(AppError::from)
    }

    pub fn create_reminder(
        &self,
        message: String,
        due_at: i64,
        task_id: Option<String>,
    ) -> Result<Reminder, AppError> {
        let message = message.trim().to_string();
        if message.is_empty() {
            return Err(AppError::InvalidInput("reminder message is required".into()));
        }
        let reminder = Reminder {
            id: uuid::Uuid::new_v4().to_string(),
            task_id,
            message,
            due_at,
            fired: false,
            created_at: now_secs(),
        };
        self.conn.execute(
            "INSERT INTO reminders (id, task_id, message, due_at, fired, created_at)
             VALUES (?1, ?2, ?3, ?4, 0, ?5)",
            params![
                reminder.id,
                reminder.task_id,
                reminder.message,
                reminder.due_at,
                reminder.created_at
            ],
        )?;
        Ok(reminder)
    }

    pub fn fire_due_reminders(&self) -> Result<Vec<Reminder>, AppError> {
        let now = now_secs();
        let mut stmt = self.conn.prepare(
            "SELECT id, task_id, message, due_at, fired, created_at FROM reminders
             WHERE fired = 0 AND due_at <= ?1 ORDER BY due_at ASC",
        )?;
        let due = stmt
            .query_map(params![now], Self::reminder_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        for reminder in &due {
            self.conn.execute(
                "UPDATE reminders SET fired = 1 WHERE id = ?1",
                params![reminder.id],
            )?;
        }
        Ok(due)
    }

    pub fn create_action(
        &self,
        tool: &str,
        arguments: &serde_json::Value,
        summary: &str,
    ) -> Result<PendingAction, AppError> {
        let action = PendingAction {
            id: uuid::Uuid::new_v4().to_string(),
            tool: tool.to_string(),
            arguments: arguments.clone(),
            summary: summary.to_string(),
            status: ActionStatus::Pending,
            created_at: now_secs(),
            expires_at: now_secs() + 300,
        };
        self.conn.execute(
            "INSERT INTO pending_actions (id, tool, arguments, summary, status, created_at, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                action.id,
                action.tool,
                action.arguments.to_string(),
                action.summary,
                action.status.as_str(),
                action.created_at,
                action.expires_at
            ],
        )?;
        Ok(action)
    }

    pub fn list_pending_actions(&self) -> Result<Vec<PendingAction>, AppError> {
        let now = now_secs();
        self.conn.execute(
            "UPDATE pending_actions SET status = ?2
             WHERE status = ?1 AND expires_at < ?3",
            params![ActionStatus::Pending.as_str(), ActionStatus::Expired.as_str(), now],
        )?;
        let mut stmt = self.conn.prepare(
            "SELECT id, tool, arguments, summary, status, created_at, expires_at
             FROM pending_actions WHERE status = ?1 ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map(params![ActionStatus::Pending.as_str()], |row| {
            let status: String = row.get(4)?;
            Ok(PendingAction {
                id: row.get(0)?,
                tool: row.get(1)?,
                arguments: serde_json::from_str(&row.get::<_, String>(2)?).unwrap_or_default(),
                summary: row.get(3)?,
                status: match status.as_str() {
                    "approved" => ActionStatus::Approved,
                    "denied" => ActionStatus::Denied,
                    "expired" => ActionStatus::Expired,
                    _ => ActionStatus::Pending,
                },
                created_at: row.get(5)?,
                expires_at: row.get(6)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(AppError::from)
    }

    pub fn resolve_action(&self, id: &str, approve: bool) -> Result<PendingAction, AppError> {
        let now = now_secs();
        let status = if approve {
            ActionStatus::Approved
        } else {
            ActionStatus::Denied
        };
        let count = self.conn.execute(
            "UPDATE pending_actions SET status = ?2
             WHERE id = ?1 AND status = ?3 AND expires_at >= ?4",
            params![
                id,
                status.as_str(),
                ActionStatus::Pending.as_str(),
                now
            ],
        )?;
        if count == 0 {
            let exists = self
                .conn
                .query_row(
                    "SELECT 1 FROM pending_actions WHERE id = ?1",
                    params![id],
                    |_| Ok(()),
                )
                .optional()?;
            if exists.is_some() {
                return Err(AppError::InvalidInput(
                    "action is no longer pending (expired or already resolved)".into(),
                ));
            }
            return Err(AppError::NotFound(format!("action {id} not found")));
        }
        let action = self
            .conn
            .query_row(
                "SELECT id, tool, arguments, summary, status, created_at, expires_at
                 FROM pending_actions WHERE id = ?1",
                params![id],
                |row| {
                    let status: String = row.get(4)?;
                    Ok(PendingAction {
                        id: row.get(0)?,
                        tool: row.get(1)?,
                        arguments: serde_json::from_str(&row.get::<_, String>(2)?).unwrap_or_default(),
                        summary: row.get(3)?,
                        status: match status.as_str() {
                            "approved" => ActionStatus::Approved,
                            "denied" => ActionStatus::Denied,
                            "expired" => ActionStatus::Expired,
                            _ => ActionStatus::Pending,
                        },
                        created_at: row.get(5)?,
                        expires_at: row.get(6)?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| AppError::NotFound(format!("action {id} not found")))?;
        Ok(action)
    }

    pub fn action_by_id(&self, id: &str) -> Result<Option<PendingAction>, AppError> {
        self.conn
            .query_row(
                "SELECT id, tool, arguments, summary, status, created_at, expires_at
                 FROM pending_actions WHERE id = ?1",
                params![id],
                |row| {
                    let status: String = row.get(4)?;
                    Ok(PendingAction {
                        id: row.get(0)?,
                        tool: row.get(1)?,
                        arguments: serde_json::from_str(&row.get::<_, String>(2)?).unwrap_or_default(),
                        summary: row.get(3)?,
                        status: match status.as_str() {
                            "approved" => ActionStatus::Approved,
                            "denied" => ActionStatus::Denied,
                            "expired" => ActionStatus::Expired,
                            _ => ActionStatus::Pending,
                        },
                        created_at: row.get(5)?,
                        expires_at: row.get(6)?,
                    })
                },
            )
            .optional()
            .map_err(AppError::from)
    }

    pub fn consume_action(&self, id: &str) -> Result<(), AppError> {
        self.conn.execute(
            "DELETE FROM pending_actions WHERE id = ?1",
            params![id],
        )?;
        Ok(())
    }
}

impl ActionStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            ActionStatus::Pending => "pending",
            ActionStatus::Approved => "approved",
            ActionStatus::Denied => "denied",
            ActionStatus::Expired => "expired",
        }
    }
}
