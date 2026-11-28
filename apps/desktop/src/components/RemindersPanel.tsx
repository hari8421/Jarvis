import { useEffect, useState } from "react";
import { api } from "../lib/api";
import type { Reminder } from "../types";
import { ScheduleFields } from "./ScheduleFields";

export function RemindersPanel() {
  const [reminders, setReminders] = useState<Reminder[]>([]);
  const [title, setTitle] = useState("");
  const [when, setWhen] = useState("");
  const [recurrence, setRecurrence] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [saving, setSaving] = useState(false);

  const refresh = () => {
    api
      .listReminders()
      .then(setReminders)
      .catch((reason) => setError(reason instanceof Error ? reason.message : String(reason)));
  };

  useEffect(refresh, []);

  const add = async () => {
    const cleanTitle = title.trim();
    const repeat = recurrence.trim();
    if (!cleanTitle) {
      setError("Enter a reminder message first.");
      return;
    }
    if (!when && !repeat) {
      setError("Pick a time or a repeat schedule.");
      return;
    }
    if (saving) return;
    setSaving(true);
    setError("");
    setNotice("");
    try {
      const due = when ? new Date(when) : null;
      if (when && (!due || Number.isNaN(due.getTime()))) {
        throw new Error("That reminder time is not valid.");
      }
      const created = await api.createReminder(cleanTitle, due?.toISOString(), repeat || undefined);
      setReminders((current) => [created, ...current.filter((item) => item.id !== created.id)]);
      setTitle("");
      setWhen("");
      setRecurrence("");
      setNotice(`Reminder set for “${cleanTitle}”.`);
      void refresh();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setSaving(false);
    }
  };

  return (
    <section className="panel">
      <header className="panel-head">
        <div>
          <h2>Reminders</h2>
          <p>Local notifications plus a walking avatar when they fire</p>
        </div>
      </header>
      <div className="inline-form">
        <input
          aria-label="Reminder title"
          value={title}
          placeholder="Remind me…"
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
          {saving ? "Setting…" : "Set"}
        </button>
      </div>
      <ScheduleFields
        idPrefix="reminder"
        due={when}
        recurrence={recurrence}
        disabled={saving}
        onDueChange={setWhen}
        onRecurrenceChange={setRecurrence}
        onSubmit={() => void add()}
      />
      <ul className="list">
        {reminders.length === 0 && <li className="empty">No reminders scheduled.</li>}
        {reminders.map((reminder) => (
          <li key={reminder.id} className="task">
            <div>
              <strong>{reminder.title}</strong>
              <small>
                {new Date(reminder.remind_at).toLocaleString()}
                {reminder.recurrence ? ` · ${reminder.recurrence}` : ""}
              </small>
            </div>
            <span className="chip">{reminder.delivered ? "Delivered" : "Scheduled"}</span>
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
