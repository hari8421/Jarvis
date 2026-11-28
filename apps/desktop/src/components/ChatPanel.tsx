import { useEffect, useRef, useState } from "react";
import { api } from "../lib/api";
import { greeting } from "../lib/format";
import type { ChatMessage, ModelInfo } from "../types";

interface Props {
  onActionsChanged: () => void;
}

export function ChatPanel({ onActionsChanged }: Props) {
  const [messages, setMessages] = useState<ChatMessage[]>([
    {
      role: "assistant",
      content: `${greeting()} Ask me for weather, news, web research, tasks, or reminders.`,
    },
  ]);
  const [input, setInput] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [models, setModels] = useState<ModelInfo[]>([]);
  const [model, setModel] = useState("");
  const chatLogRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    Promise.all([api.listModels(), api.getSettings()])
      .then(([result, current]) => {
        setModels(result.models);
        setModel(
          current.model ||
            result.models.find((entry) => entry.loaded)?.id ||
            result.models[0]?.id ||
            "",
        );
      })
      .catch((reason) => setError(reason instanceof Error ? reason.message : String(reason)));
  }, []);

  // Scroll only the chat log. scrollIntoView can scroll the whole dashboard
  // window, which looked like the screen flickering down while JARVIS replied.
  useEffect(() => {
    const log = chatLogRef.current;
    if (log) log.scrollTop = log.scrollHeight;
  }, [messages]);

  const send = async () => {
    const text = input.trim();
    if (!text || busy) return;
    const history = messages.filter((message) => message.role === "user" || message.role === "assistant");
    setMessages((current) => [...current, { role: "user", content: text }]);
    setInput("");
    setBusy(true);
    setError("");
    try {
      const response = await api.chat(text, history, model || undefined);
      setMessages((current) => [...current, response.message]);
      if (response.action_required) onActionsChanged();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="panel chat-panel">
      <header className="panel-head">
        <div>
          <h2>Agent</h2>
          <p>{busy ? "Working through tools and the local model…" : "Local model with approval-gated tools"}</p>
        </div>
        <select
          aria-label="Model"
          className="select compact"
          value={model}
          onChange={(event) => setModel(event.target.value)}
        >
          <option value="">Auto</option>
          {models.map((entry) => (
            <option key={`${entry.provider}-${entry.id}`} value={entry.id}>
              {entry.name}
              {entry.loaded ? " · loaded" : ""}
            </option>
          ))}
        </select>
      </header>

      <div className="chat-log" ref={chatLogRef}>
        {messages.length === 0 && (
          <p className="empty">
            Ask JARVIS to search the web, summarize tasks, fetch news, or scrape a page.
          </p>
        )}
        {messages.map((message, index) => (
          <div key={`${index}-${message.role}`} className={`bubble ${message.role}`}>
            <span className="bubble-role">{message.role}</span>
            <p>{message.content}</p>
          </div>
        ))}
        {busy && (
          <div className="bubble assistant thinking-bubble" role="status" aria-live="polite">
            <span className="bubble-role">assistant</span>
            <p>
              <span className="typing-dots" aria-hidden="true">
                <i />
                <i />
                <i />
              </span>
              JARVIS is working…
            </p>
          </div>
        )}
      </div>

      {error && <p className="error">{error}</p>}
      <div className="composer">
        <input
          aria-label="Message"
          value={input}
          placeholder="Ask JARVIS…"
          onChange={(event) => setInput(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.shiftKey) {
              event.preventDefault();
              void send();
            }
          }}
        />
        <button type="button" className="button primary" disabled={busy} onClick={() => void send()}>
          {busy && <span className="button-spinner" aria-hidden="true" />}
          {busy ? "Thinking…" : "Send"}
        </button>
      </div>
    </section>
  );
}
