import { useEffect, useState } from "react";
import { useTauriEvent } from "../hooks/useTauriEvent";
import { api } from "../lib/api";
import { formatDue, formatRelative, looksLikeAgentPrompt } from "../lib/format";
import type { Task, TaskRun } from "../types";
import { ScheduleFields } from "./ScheduleFields";

export function TasksPanel() {
  const [tasks, setTasks] = useState<Task[]>([]);
  const [title, setTitle] = useState("");
  const [due, setDue] = useState("");
  const [recurrence, setRecurrence] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [saving, setSaving] = useState(false);
  const [deletingId, setDeletingId] = useState<string | null>(null);
  const [executeOverride, setExecuteOverride] = useState<boolean | null>(null);
  const [runningIds, setRunningIds] = useState<string[]>([]);

  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(""), 4000);
    return () => window.clearTimeout(timer);
  }, [notice]);

  const refresh = () => {
    api
      .listTasks()
      .then(setTasks)
      .catch((reason) => setError(reason instanceof Error ? reason.message : String(reason)));
  };

  useEffect(refresh, []);
  useTauriEvent<Task>("jarvis-task-due", refresh);
  useTauriEvent<Task>("jarvis-task-running", (task) => {
    setRunningIds((current) => [...new Set([...current, task.id])]);
    refresh();
  });
  useTauriEvent<TaskRun>("jarvis-task-result", (run) => {
    setRunningIds((current) => current.filter((id) => id !== run.task_id));
    refresh();
  });

  const add = async () => {
    const cleanTitle = title.trim();
    if (!cleanTitle) {
      setError("Enter a task title first.");
      return;
    }
    if (saving) return;
    setSaving(true);
    setError("");
    setNotice("");
    try {
      const dueAt = due ? new Date(due).toISOString() : undefined;
      if (dueAt && Number.isNaN(Date.parse(dueAt))) {
        throw new Error("That due time is not valid.");
      }
      const created = await api.createTask(
        cleanTitle,
        undefined,
        dueAt,
        recurrence.trim() || undefined,
        executeOverride ?? looksLikeAgentPrompt(cleanTitle),
      );
      setTasks((current) => [created, ...current.filter((task) => task.id !== created.id)]);
      setTitle("");
      setDue("");
      setRecurrence("");
      setExecuteOverride(null);
      setNotice(
        created.execute
          ? `Added “${cleanTitle}”. JARVIS will answer it on schedule.`
          : `Added “${cleanTitle}”.`,
      );
      void refresh();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setSaving(false);
    }
  };

  const complete = async (id: string) => {
    try {
      await api.completeTask(id);
      setNotice("Task completed.");
      setError("");
      refresh();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    }
  };

  const remove = async (task: Task) => {
    if (deletingId) return;
    setDeletingId(task.id);
    setError("");
    setNotice("");
    try {
      await api.deleteTask(task.id);
      setTasks((current) => current.filter((item) => item.id !== task.id));
      setNotice(`Deleted “${task.title}”.`);
      void refresh();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setDeletingId(null);
    }
  };

  return (
    <section className="panel">
      <header className="panel-head">
        <div>
          <h2>Tasks</h2>
          <p>{tasks.filter((task) => !task.completed).length} open · scheduled tasks walk the dock</p>
        </div>
      </header>
      <div className="inline-form">
        <input
          aria-label="New task"
          value={title}
          placeholder="Add a task…"
          disabled={saving}
          onChange={(event) => setTitle(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") void add();
          }}
        />
        <button
          type="button"
          className="button"
          disabled={saving || !title.trim()}
          onClick={() => void add()}
        >
          {saving && <span className="button-spinner" aria-hidden="true" />}
          {saving ? "Adding…" : "Add"}
        </button>
      </div>
      <ScheduleFields
        idPrefix="task"
        due={due}
        recurrence={recurrence}
        disabled={saving}
        onDueChange={setDue}
        onRecurrenceChange={setRecurrence}
        onSubmit={() => void add()}
      />
      <label className="toggle">
        <input
          type="checkbox"
          checked={executeOverride ?? looksLikeAgentPrompt(title)}
          disabled={saving}
          onChange={(event) => setExecuteOverride(event.target.checked)}
        />
        JARVIS answers this on schedule
      </label>
      <p className="hint">
        Agent tasks use read-only tools and post their answer to chat; checklist tasks only notify.
      </p>
      <ul className="list">
        {tasks.length === 0 && <li className="empty">No tasks yet.</li>}
        {tasks.map((task) => (
          <li key={task.id} className={task.completed ? "task done" : "task"}>
            <div className="task-copy">
              <strong>
                {task.title}
                {task.execute && <span className="chip chip-quiet task-kind">Agent</span>}
              </strong>
              <small>
                {formatRelative(task.created_at)}
                {task.due_at ? ` · ${formatDue(task.due_at)}` : ""}
                {task.recurrence ? ` · ${task.recurrence}` : ""}
                {task.execute && task.last_run_at ? ` · ran ${formatRelative(task.last_run_at)}` : ""}
              </small>
              {task.execute && runningIds.includes(task.id) && (
                <small className="task-running">JARVIS is working on the answer…</small>
              )}
              {task.execute && task.last_error && (
                <small className="error-text">Last run failed: {task.last_error}</small>
              )}
              {task.execute && task.last_output && (
                <details className="task-output">
                  <summary>Last answer</summary>
                  <pre>{task.last_output}</pre>
                </details>
              )}
            </div>
            <div className="task-actions">
              {!task.completed && (
                <button
                  type="button"
                  className="chip"
                  disabled={deletingId === task.id}
                  onClick={() => void complete(task.id)}
                >
                  Complete
                </button>
              )}
              <button
                type="button"
                className="chip chip-danger"
                aria-label={`Delete ${task.title}`}
                title="Delete task (works for completed tasks too)"
                disabled={deletingId === task.id}
                onClick={() => void remove(task)}
              >
                {deletingId === task.id ? "Deleting…" : "Delete"}
              </button>
            </div>
          </li>
        ))}
      </ul>
      <p className="form-feedback" aria-live="polite">
        {notice && <span className="success">{notice}</span>}
        {error && <span className="error-text">{error}</span>}
      </p>
    </section>
  );
}
