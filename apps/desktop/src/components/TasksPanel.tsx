import { useEffect, useState } from "react";
import { api } from "../lib/api";
import { formatDue, formatRelative } from "../lib/format";
import type { Task } from "../types";
import { ScheduleFields } from "./ScheduleFields";

export function TasksPanel() {
  const [tasks, setTasks] = useState<Task[]>([]);
  const [title, setTitle] = useState("");
  const [due, setDue] = useState("");
  const [recurrence, setRecurrence] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [saving, setSaving] = useState(false);

  const refresh = () => {
    api
      .listTasks()
      .then(setTasks)
      .catch((reason) => setError(reason instanceof Error ? reason.message : String(reason)));
  };

  useEffect(refresh, []);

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
      );
      setTasks((current) => [created, ...current.filter((task) => task.id !== created.id)]);
      setTitle("");
      setDue("");
      setRecurrence("");
      setNotice(`Added “${cleanTitle}”.`);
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
      <ul className="list">
        {tasks.length === 0 && <li className="empty">No tasks yet.</li>}
        {tasks.map((task) => (
          <li key={task.id} className={task.completed ? "task done" : "task"}>
            <div>
              <strong>{task.title}</strong>
              <small>
                {formatRelative(task.created_at)}
                {task.due_at ? ` · ${formatDue(task.due_at)}` : ""}
                {task.recurrence ? ` · ${task.recurrence}` : ""}
              </small>
            </div>
            {!task.completed && (
              <button type="button" className="chip" onClick={() => void complete(task.id)}>
                Complete
              </button>
            )}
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
