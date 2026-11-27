import { useEffect, useState } from "react";
import { api } from "../lib/api";
import type { Reminder } from "../types";

export function RemindersPanel() {
  const [reminders, setReminders] = useState<Reminder[]>([]);
  const [title, setTitle] = useState("");
  const [when, setWhen] = useState("");
  const [error, setError] = useState("");

  const refresh = () => {
    api
      .listReminders()
      .then(setReminders)
      .catch((reason) => setError(reason instanceof Error ? reason.message : String(reason)));
  };

  useEffect(refresh, []);

  const add = async () => {
    const due = new Date(when);
    if (!title.trim() || Number.isNaN(due.getTime())) return;
    try {
      await api.createReminder(title.trim(), due.toISOString());
      setTitle("");
      setWhen("");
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
          <h2>Reminders</h2>
          <p>Local notifications plus a walking avatar when they fire</p>
        </div>
      </header>
      <div className="inline-form">
        <input
          aria-label="Reminder title"
          value={title}
          placeholder="Remind me…"
          onChange={(event) => setTitle(event.target.value)}
        />
        <input
          aria-label="Reminder time"
          type="datetime-local"
          value={when}
          onChange={(event) => setWhen(event.target.value)}
        />
        <button type="button" className="button" onClick={() => void add()}>
          Set
        </button>
      </div>
      <ul className="list">
        {reminders.length === 0 && <li className="empty">No reminders scheduled.</li>}
        {reminders.map((reminder) => (
          <li key={reminder.id} className="task">
            <div>
              <strong>{reminder.title}</strong>
              <small>{new Date(reminder.remind_at).toLocaleString()}</small>
            </div>
            <span className="chip">{reminder.delivered ? "Delivered" : "Scheduled"}</span>
          </li>
        ))}
      </ul>
      {error && <p className="error">{error}</p>}
    </section>
  );
}
