use std::path::PathBuf;

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::AppError;
use crate::models::{
    looks_like_agent_prompt, now_secs, truncate_chars, ActionStatus, PendingAction, Reminder,
    Settings, Task, MAX_TASK_OUTPUT_CHARS,
};
use crate::schedule::Recurrence;

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool, AppError> {
    let sql = format!("PRAGMA table_info({table})");
    let mut stmt = conn.prepare(&sql)?;
    let names = stmt.query_map([], |row| row.get::<_, String>(1))?;
    Ok(names
        .collect::<Result<Vec<_>, _>>()?
        .iter()
        .any(|name| name == column))
}

fn normalize_recurrence(value: Option<&str>) -> Result<Option<String>, AppError> {
    Recurrence::normalize(value).map_err(AppError::InvalidInput)
}

fn recurrence_rule(text: &str) -> Result<Recurrence, AppError> {
    Recurrence::parse(text)
        .map_err(AppError::InvalidInput)?
        .ok_or_else(|| AppError::InvalidInput("invalid recurrence rule".into()))
}

fn recurring_due(
    due_at: Option<i64>,
    recurrence: &Option<String>,
    now: i64,
) -> Result<Option<i64>, AppError> {
    match recurrence {
        None => Ok(due_at),
        Some(text) => {
            let rule = recurrence_rule(text)?;
            Ok(Some(rule.advance_past(due_at.unwrap_or(now), now)))
        }
    }
}

/// Older databases stored every task as a notification-only item. Mark the
/// ones whose title is clearly a request so they start producing answers.
fn migrate_agent_tasks(conn: &Connection) -> Result<(), AppError> {
    let rows = {
        let mut stmt = conn.prepare("SELECT id, title FROM tasks WHERE execute = 0")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    for (id, title) in rows {
        if looks_like_agent_prompt(&title) {
            conn.execute("UPDATE tasks SET execute = 1 WHERE id = ?1", params![id])?;
        }
    }
    Ok(())
}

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
               recurrence TEXT,
               completed INTEGER NOT NULL DEFAULT 0,
               created_at INTEGER NOT NULL,
               updated_at INTEGER NOT NULL,
               execute INTEGER NOT NULL DEFAULT 0,
               last_run_at INTEGER,
               last_output TEXT,
               last_error TEXT
             );
             CREATE TABLE IF NOT EXISTS reminders (
               id TEXT PRIMARY KEY,
               task_id TEXT,
               message TEXT NOT NULL,
               due_at INTEGER NOT NULL,
               recurrence TEXT,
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
        if !has_column(&conn, "tasks", "due_at")? {
            conn.execute_batch("ALTER TABLE tasks ADD COLUMN due_at INTEGER;")?;
        }
        if !has_column(&conn, "tasks", "recurrence")? {
            conn.execute_batch("ALTER TABLE tasks ADD COLUMN recurrence TEXT;")?;
        }
        let execute_added = !has_column(&conn, "tasks", "execute")?;
        if execute_added {
            conn.execute_batch(
                "ALTER TABLE tasks ADD COLUMN execute INTEGER NOT NULL DEFAULT 0;",
            )?;
        }
        if !has_column(&conn, "tasks", "last_run_at")? {
            conn.execute_batch("ALTER TABLE tasks ADD COLUMN last_run_at INTEGER;")?;
        }
        if !has_column(&conn, "tasks", "last_output")? {
            conn.execute_batch("ALTER TABLE tasks ADD COLUMN last_output TEXT;")?;
        }
        if !has_column(&conn, "tasks", "last_error")? {
            conn.execute_batch("ALTER TABLE tasks ADD COLUMN last_error TEXT;")?;
        }
        if execute_added {
            migrate_agent_tasks(&conn)?;
        }
        if !has_column(&conn, "reminders", "task_id")? {
            conn.execute_batch("ALTER TABLE reminders ADD COLUMN task_id TEXT;")?;
        }
        if !has_column(&conn, "reminders", "recurrence")? {
            conn.execute_batch("ALTER TABLE reminders ADD COLUMN recurrence TEXT;")?;
        }
        let store = Self { conn };
        store.seed_settings()?;
        Ok(store)
    }

    fn seed_settings(&self) -> Result<(), AppError> {
        let defaults = Settings::default();
        let bridge_token = uuid::Uuid::new_v4().simple().to_string();
        let entries = [
            ("provider", defaults.provider),
            ("ollama_base_url", defaults.ollama_base_url),
            ("lm_studio_base_url", defaults.lm_studio_base_url),
            ("model", String::new()),
            ("pulse_seconds", defaults.pulse_seconds.to_string()),
            ("notifications", defaults.notifications.to_string()),
            ("sound_enabled", defaults.sound_enabled.to_string()),
            ("autostart", defaults.autostart.to_string()),
            ("bridge_port", defaults.bridge_port.to_string()),
            ("bridge_expose_lan", defaults.bridge_expose_lan.to_string()),
            ("bridge_token", bridge_token),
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
            sound_enabled: raw("sound_enabled", "true").parse().unwrap_or(true),
            autostart: raw("autostart", "true").parse().unwrap_or(true),
            bridge_port: raw("bridge_port", "17890").parse().unwrap_or(17890),
            bridge_expose_lan: raw("bridge_expose_lan", "false").parse().unwrap_or(false),
            bridge_token: raw("bridge_token", ""),
        })
    }

    pub fn update_settings(&mut self, settings: &Settings) -> Result<Settings, AppError> {
        // The pairing token is generated locally and is never accepted from a
        // settings payload. This prevents a LAN client from replacing the
        // secret or turning off authentication.
        let bridge_token = self.get_settings()?.bridge_token;
        let entries = [
            ("provider", settings.provider.clone()),
            ("ollama_base_url", settings.ollama_base_url.clone()),
            ("lm_studio_base_url", settings.lm_studio_base_url.clone()),
            ("model", settings.model.clone().unwrap_or_default()),
            ("pulse_seconds", settings.pulse_seconds.to_string()),
            ("notifications", settings.notifications.to_string()),
            ("sound_enabled", settings.sound_enabled.to_string()),
            ("autostart", settings.autostart.to_string()),
            ("bridge_port", settings.bridge_port.to_string()),
            ("bridge_expose_lan", settings.bridge_expose_lan.to_string()),
            ("bridge_token", bridge_token),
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
            recurrence: row.get(4)?,
            completed: row.get::<_, i64>(5)? != 0,
            created_at: row.get(6)?,
            updated_at: row.get(7)?,
            execute: row.get::<_, i64>(8)? != 0,
            last_run_at: row.get(9)?,
            last_output: row.get(10)?,
            last_error: row.get(11)?,
        })
    }

    pub fn list_tasks(&self) -> Result<Vec<Task>, AppError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, notes, due_at, recurrence, completed, created_at, updated_at, execute, last_run_at, last_output, last_error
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
        recurrence: Option<&str>,
        execute: bool,
    ) -> Result<Task, AppError> {
        let title = title.trim().to_string();
        if title.is_empty() {
            return Err(AppError::InvalidInput("task title is required".into()));
        }
        let now = now_secs();
        let recurrence = normalize_recurrence(recurrence)?;
        let due_at = recurring_due(due_at, &recurrence, now)?;
        let task = Task {
            id: uuid::Uuid::new_v4().to_string(),
            title,
            notes,
            due_at,
            recurrence,
            completed: false,
            created_at: now,
            updated_at: now,
            execute,
            last_run_at: None,
            last_output: None,
            last_error: None,
        };
        self.conn.execute(
            "INSERT INTO tasks (id, title, notes, due_at, recurrence, completed, created_at, updated_at, execute)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7, ?8)",
            params![
                task.id,
                task.title,
                task.notes,
                task.due_at,
                task.recurrence,
                task.created_at,
                task.updated_at,
                i64::from(task.execute)
            ],
        )?;
        Ok(task)
    }

    /// Move a recurring task to its next occurrence, or clear `due_at` for a
    /// one-off task so it cannot fire again after the announcement TTL. The
    /// expected due timestamp prevents an old scan from advancing a task that
    /// was rescheduled meanwhile.
    pub fn advance_task_after_due(
        &self,
        id: &str,
        expected_due: i64,
    ) -> Result<Option<Task>, AppError> {
        let current: Option<Task> = self
            .conn
            .query_row(
                "SELECT id, title, notes, due_at, recurrence, completed, created_at, updated_at, execute, last_run_at, last_output, last_error
                 FROM tasks WHERE id = ?1 AND completed = 0 AND due_at = ?2",
                params![id, expected_due],
                Self::task_from_row,
            )
            .optional()?;
        let Some(task) = current else {
            return Ok(None);
        };
        let next_due = match task.recurrence.as_deref() {
            Some(text) => {
                let rule = recurrence_rule(text)?;
                Some(rule.advance_past(expected_due, now_secs()))
            }
            None => None,
        };
        let updated = self.conn.execute(
            "UPDATE tasks SET due_at = ?2, updated_at = ?3 WHERE id = ?1 AND due_at = ?4 AND completed = 0",
            params![id, next_due, now_secs(), expected_due],
        )?;
        if updated == 0 {
            return Ok(None);
        }
        self.conn
            .query_row(
                "SELECT id, title, notes, due_at, recurrence, completed, created_at, updated_at, execute, last_run_at, last_output, last_error
                 FROM tasks WHERE id = ?1",
                params![id],
                Self::task_from_row,
            )
            .optional()
            .map_err(AppError::from)
    }

    /// Record the outcome of a scheduled agent run. Returns `None` when the
    /// task was deleted while the model was working.
    pub fn record_task_run(
        &self,
        id: &str,
        output: Option<&str>,
        error: Option<&str>,
    ) -> Result<Option<Task>, AppError> {
        let output = output.map(|value| truncate_chars(value, MAX_TASK_OUTPUT_CHARS));
        let error = error.map(|value| truncate_chars(value, 2_000));
        let count = self.conn.execute(
            "UPDATE tasks SET last_run_at = ?2, last_output = ?3, last_error = ?4, updated_at = ?2
             WHERE id = ?1",
            params![id, now_secs(), output, error],
        )?;
        if count == 0 {
            return Ok(None);
        }
        self.conn
            .query_row(
                "SELECT id, title, notes, due_at, recurrence, completed, created_at, updated_at, execute, last_run_at, last_output, last_error
                 FROM tasks WHERE id = ?1",
                params![id],
                Self::task_from_row,
            )
            .optional()
            .map_err(AppError::from)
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
                "SELECT id, title, notes, due_at, recurrence, completed, created_at, updated_at, execute, last_run_at, last_output, last_error FROM tasks WHERE id = ?1",
                params![id],
                Self::task_from_row,
            )
            .map_err(AppError::from)
    }

    /// Permanently delete a task in any state. Reminders attached to the task
    /// are removed with it so they cannot fire after the task is gone.
    pub fn delete_task(&self, id: &str) -> Result<bool, AppError> {
        // `unchecked_transaction` avoids needing `&mut self`; no transaction is active here.
        let tx = self.conn.unchecked_transaction()?;
        let exists: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM tasks WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        if exists.is_none() {
            return Ok(false);
        }
        tx.execute("DELETE FROM reminders WHERE task_id = ?1", params![id])?;
        let deleted = tx.execute("DELETE FROM tasks WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(deleted > 0)
    }

    fn reminder_from_row(row: &rusqlite::Row<'_>) -> Result<Reminder, rusqlite::Error> {
        Ok(Reminder {
            id: row.get(0)?,
            task_id: row.get(1)?,
            message: row.get(2)?,
            due_at: row.get(3)?,
            recurrence: row.get(4)?,
            fired: row.get::<_, i64>(5)? != 0,
            created_at: row.get(6)?,
        })
    }

    pub fn list_reminders(&self) -> Result<Vec<Reminder>, AppError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, task_id, message, due_at, recurrence, fired, created_at FROM reminders
             ORDER BY due_at ASC",
        )?;
        let rows = stmt.query_map([], Self::reminder_from_row)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(AppError::from)
    }

    pub fn create_reminder(
        &self,
        message: String,
        due_at: Option<i64>,
        task_id: Option<String>,
        recurrence: Option<&str>,
    ) -> Result<Reminder, AppError> {
        let message = message.trim().to_string();
        if message.is_empty() {
            return Err(AppError::InvalidInput("reminder message is required".into()));
        }
        let now = now_secs();
        let recurrence = normalize_recurrence(recurrence)?;
        let due_at = recurring_due(due_at, &recurrence, now)?.ok_or_else(|| {
            AppError::InvalidInput("reminder needs a time or a repeat schedule".into())
        })?;
        let reminder = Reminder {
            id: uuid::Uuid::new_v4().to_string(),
            task_id,
            message,
            due_at,
            recurrence,
            fired: false,
            created_at: now,
        };
        self.conn.execute(
            "INSERT INTO reminders (id, task_id, message, due_at, recurrence, fired, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6)",
            params![
                reminder.id,
                reminder.task_id,
                reminder.message,
                reminder.due_at,
                reminder.recurrence,
                reminder.created_at
            ],
        )?;
        Ok(reminder)
    }

    /// Permanently delete a reminder whether it is still scheduled or already delivered.
    pub fn delete_reminder(&self, id: &str) -> Result<bool, AppError> {
        let deleted = self
            .conn
            .execute("DELETE FROM reminders WHERE id = ?1", params![id])?;
        Ok(deleted > 0)
    }

    pub fn fire_due_reminders(&self) -> Result<Vec<Reminder>, AppError> {
        let now = now_secs();
        let mut stmt = self.conn.prepare(
            "SELECT id, task_id, message, due_at, recurrence, fired, created_at FROM reminders
             WHERE fired = 0 AND due_at <= ?1 ORDER BY due_at ASC",
        )?;
        let due = stmt
            .query_map(params![now], Self::reminder_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        for reminder in &due {
            let repeating = match reminder.recurrence.as_deref() {
                Some(text) => match recurrence_rule(text) {
                    Ok(rule) => Some(rule.advance_past(reminder.due_at, now)),
                    Err(error) => {
                        eprintln!("[jarvis] invalid stored recurrence: {error}");
                        None
                    }
                },
                None => None,
            };
            match repeating {
                Some(next_due) => {
                    self.conn.execute(
                        "UPDATE reminders SET due_at = ?2, fired = 0 WHERE id = ?1",
                        params![reminder.id, next_due],
                    )?;
                }
                None => {
                    self.conn.execute(
                        "UPDATE reminders SET fired = 1 WHERE id = ?1",
                        params![reminder.id],
                    )?;
                }
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn test_store() -> Store {
        Store::open(PathBuf::from(":memory:")).expect("in-memory store")
    }

    #[test]
    fn agent_tasks_store_bounded_output_and_clear_one_shot_due_time() {
        let store = test_store();
        let now = now_secs();
        let task = store
            .create_task(
                "Can you research the best stocks?".into(),
                None,
                Some(now - 10),
                Some("every 5 minutes"),
                true,
            )
            .expect("agent task");
        assert!(task.execute);
        assert!(task.due_at.unwrap_or(0) > now);

        let due = now - 10;
        store
            .conn
            .execute(
                "UPDATE tasks SET due_at = ?2 WHERE id = ?1",
                params![task.id, due],
            )
            .expect("force due task");
        let advanced = store
            .advance_task_after_due(&task.id, due)
            .expect("advance task")
            .expect("task still exists");
        assert!(advanced.due_at.unwrap_or(0) > now);

        let long_output = "x".repeat(MAX_TASK_OUTPUT_CHARS + 200);
        let recorded = store
            .record_task_run(&task.id, Some(&long_output), None)
            .expect("record run")
            .expect("task still exists");
        assert_eq!(
            recorded.last_output.expect("output").chars().count(),
            MAX_TASK_OUTPUT_CHARS + "\n\n[truncated]".chars().count()
        );
        assert!(recorded.last_run_at.is_some());

        let one_shot = store
            .create_task("Check the weather".into(), None, Some(now - 5), None, true)
            .expect("one-shot task");
        let cleared = store
            .advance_task_after_due(&one_shot.id, now - 5)
            .expect("advance one-shot")
            .expect("task still exists");
        assert!(cleared.due_at.is_none());
    }

    #[test]
    fn migrates_request_tasks_from_older_databases() {
        let path = std::env::temp_dir().join(format!(
            "jarvis-task-migration-{}.sqlite",
            uuid::Uuid::new_v4().simple()
        ));
        {
            let conn = Connection::open(&path).expect("old database");
            conn.execute_batch(
                "CREATE TABLE tasks (
                   id TEXT PRIMARY KEY, title TEXT NOT NULL, notes TEXT,
                   due_at INTEGER, recurrence TEXT, completed INTEGER NOT NULL DEFAULT 0,
                   created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
                 );
                 INSERT INTO tasks (id, title, notes, due_at, recurrence, completed, created_at, updated_at)
                 VALUES ('prompt', 'can you get me the best stocks every 2 mins', NULL, NULL, NULL, 0, 1, 1),
                        ('chore', 'Buy milk', NULL, NULL, NULL, 0, 1, 1);",
            )
            .expect("seed old database");
        }
        let store = Store::open(path.clone()).expect("migrated store");
        let tasks = store.list_tasks().expect("tasks");
        assert!(tasks.iter().find(|task| task.id == "prompt").unwrap().execute);
        assert!(!tasks.iter().find(|task| task.id == "chore").unwrap().execute);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn settings_updates_cannot_replace_the_bridge_token() {
        let mut store = test_store();
        let original = store.get_settings().expect("settings").bridge_token;
        assert!(!original.is_empty());
        let mut changed = store.get_settings().expect("settings");
        changed.bridge_token = "attacker-token".into();
        store.update_settings(&changed).expect("update settings");
        assert_eq!(store.get_settings().expect("settings").bridge_token, original);
    }

    #[test]
    fn recurring_reminders_advance_without_becoming_delivered() {
        let store = test_store();
        let now = now_secs();
        store
            .conn
            .execute(
                "INSERT INTO reminders (id, task_id, message, due_at, recurrence, fired, created_at)
                 VALUES (?1, NULL, ?2, ?3, ?4, 0, ?5)",
                params!["repeat", "Hydrate", now - 60, "every hour", now],
            )
            .expect("insert recurring reminder");

        let due = store.fire_due_reminders().expect("fire due reminders");
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].id, "repeat");

        let reminders = store.list_reminders().expect("list reminders");
        let reminder = reminders
            .iter()
            .find(|item| item.id == "repeat")
            .expect("recurring reminder");
        assert!(!reminder.fired);
        assert!(reminder.due_at > now);
        assert_eq!(reminder.recurrence.as_deref(), Some("every hour"));
    }

    #[test]
    fn one_shot_reminders_are_marked_delivered() {
        let store = test_store();
        let now = now_secs();
        store
            .conn
            .execute(
                "INSERT INTO reminders (id, task_id, message, due_at, recurrence, fired, created_at)
                 VALUES (?1, NULL, ?2, ?3, NULL, 0, ?4)",
                params!["once", "Standup", now - 60, now],
            )
            .expect("insert one-shot reminder");

        let due = store.fire_due_reminders().expect("fire due reminders");
        assert_eq!(due.len(), 1);
        let reminders = store.list_reminders().expect("list reminders");
        let reminder = reminders
            .iter()
            .find(|item| item.id == "once")
            .expect("one-shot reminder");
        assert!(reminder.fired);
        assert_eq!(reminder.due_at, now - 60);
    }

    #[test]
    fn deletes_tasks_in_any_state_with_linked_reminders() {
        let store = test_store();
        let open = store
            .create_task("Open".into(), None, None, None, false)
            .expect("open task");
        let done = store
            .create_task("Done".into(), None, None, None, false)
            .expect("done task");
        store.complete_task(&done.id).expect("complete task");
        store
            .create_reminder("Linked".into(), Some(now_secs() + 60), Some(open.id.clone()), None)
            .expect("linked reminder");

        assert!(store.delete_task(&done.id).expect("delete completed task"));
        assert!(store.delete_task(&open.id).expect("delete open task"));
        assert!(store.list_tasks().expect("tasks").is_empty());
        assert!(store.list_reminders().expect("reminders").is_empty());
        assert!(!store.delete_task("missing").expect("missing task"));
    }

    #[test]
    fn deletes_reminders_in_any_state() {
        let store = test_store();
        let now = now_secs();
        store
            .conn
            .execute(
                "INSERT INTO reminders (id, task_id, message, due_at, recurrence, fired, created_at)
                 VALUES (?1, NULL, ?2, ?3, NULL, 1, ?4)",
                params!["fired", "Delivered", now - 60, now],
            )
            .expect("insert delivered reminder");
        let scheduled = store
            .create_reminder("Scheduled".into(), Some(now + 60), None, None)
            .expect("scheduled reminder");

        assert!(store.delete_reminder("fired").expect("delete delivered"));
        assert!(store.delete_reminder(&scheduled.id).expect("delete scheduled"));
        assert!(store.list_reminders().expect("reminders").is_empty());
        assert!(!store.delete_reminder("missing").expect("missing reminder"));
    }
}
