import { useEffect, useRef, useState } from "react";
import type { DragEvent } from "react";
import { useTauriEvent } from "../hooks/useTauriEvent";
import { api } from "../lib/api";
import { greeting } from "../lib/format";
import type { AttachmentContext, ChatMessage, ModelInfo, TaskRun } from "../types";

interface Props {
  onActionsChanged: () => void;
}

const MAX_FILE_BYTES = 10 * 1024 * 1024;
const MAX_ATTACHMENTS = 5;

function guessMime(name: string): string {
  const extension = name.split(".").pop()?.toLowerCase() ?? "";
  const known: Record<string, string> = {
    txt: "text/plain",
    md: "text/markdown",
    json: "application/json",
    jsonl: "application/json",
    csv: "text/csv",
    tsv: "text/tab-separated-values",
    html: "text/html",
    htm: "text/html",
    xml: "application/xml",
    pdf: "application/pdf",
    docx: "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    png: "image/png",
    jpg: "image/jpeg",
    jpeg: "image/jpeg",
    gif: "image/gif",
    webp: "image/webp",
  };
  return known[extension] ?? "application/octet-stream";
}

function readAsBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(new Error(`Could not read ${file.name}.`));
    reader.onload = () => {
      const result = String(reader.result ?? "");
      resolve(result.slice(result.indexOf(",") + 1));
    };
    reader.readAsDataURL(file);
  });
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function ChatPanel({ onActionsChanged }: Props) {
  const [messages, setMessages] = useState<ChatMessage[]>([
    {
      role: "assistant",
      content: `${greeting()} Ask me for weather, news, web research, tasks, reminders, or attach a file for analysis.`,
    },
  ]);
  const [input, setInput] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [models, setModels] = useState<ModelInfo[]>([]);
  const [model, setModel] = useState("");
  const [attachments, setAttachments] = useState<AttachmentContext[]>([]);
  const [attachmentBusy, setAttachmentBusy] = useState(false);
  const [attachmentError, setAttachmentError] = useState("");
  const [dragging, setDragging] = useState(false);
  const chatLogRef = useRef<HTMLDivElement>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);

  useTauriEvent<TaskRun>("jarvis-task-result", (run) => {
    const content = run.error
      ? `Scheduled task “${run.title}” failed: ${run.error}`
      : `Scheduled task “${run.title}”:\n${run.output}`;
    setMessages((current) => [...current, { role: "assistant", content }]);
  });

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
  }, [messages, attachments, attachmentBusy]);

  const addFiles = async (files: FileList | File[]) => {
    setAttachmentError("");
    const slots = MAX_ATTACHMENTS - attachments.length;
    if (slots <= 0) {
      setAttachmentError(`You can attach up to ${MAX_ATTACHMENTS} files at once.`);
      return;
    }
    const selected = Array.from(files);
    if (selected.length > slots) {
      setAttachmentError(`Only the first ${slots} file(s) were added; the limit is ${MAX_ATTACHMENTS}.`);
    }
    for (const file of selected.slice(0, slots)) {
      if (file.size > MAX_FILE_BYTES) {
        setAttachmentError(`${file.name} is too large. The limit is 10 MB.`);
        continue;
      }
      setAttachmentBusy(true);
      try {
        const data = await readAsBase64(file);
        const analyzed = await api.analyzeAttachment(
          file.name,
          file.type || guessMime(file.name),
          data,
        );
        setAttachments((current) => [...current, analyzed]);
      } catch (reason) {
        setAttachmentError(reason instanceof Error ? reason.message : String(reason));
      } finally {
        setAttachmentBusy(false);
      }
    }
  };

  const onDrop = (event: DragEvent<HTMLElement>) => {
    event.preventDefault();
    setDragging(false);
    if (event.dataTransfer.files.length > 0) {
      void addFiles(event.dataTransfer.files);
    }
  };

  const clearChat = () => {
    if (busy || attachmentBusy) return;
    setMessages([]);
    setInput("");
    setAttachments([]);
    setAttachmentError("");
    setError("");
    if (fileInputRef.current) fileInputRef.current.value = "";
  };

  const send = async () => {
    const text = input.trim();
    if ((!text && attachments.length === 0) || busy || attachmentBusy) return;
    const history = messages.filter(
      (message) => message.role === "user" || message.role === "assistant",
    );
    const attached = attachments.map((item) => item.name).join(", ");
    const visible = attached ? `${text || "Analyze this file"}\n[Attached: ${attached}]` : text;
    setMessages((current) => [...current, { role: "user", content: visible }]);
    setInput("");
    setBusy(true);
    setError("");
    try {
      const response = await api.chat(text || "Analyze the attached file.", history, model || undefined, attachments);
      setMessages((current) => [...current, response.message]);
      setAttachments([]);
      if (response.action_required) onActionsChanged();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section
      className={`panel chat-panel${dragging ? " is-dragging" : ""}`}
      onDragEnter={(event) => {
        event.preventDefault();
        setDragging(true);
      }}
      onDragOver={(event) => event.preventDefault()}
      onDragLeave={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node)) setDragging(false);
      }}
      onDrop={onDrop}
    >
      <header className="panel-head">
        <div>
          <h2>Agent</h2>
          <p>
            {busy
              ? "Working through tools and the local model…"
              : "Local model with approval-gated tools"}
          </p>
        </div>
        <div className="panel-head-actions">
          <button
            type="button"
            className="chip chip-quiet"
            aria-label="Clear chat"
            title="Clear the conversation"
            disabled={busy || attachmentBusy}
            onClick={clearChat}
          >
            Clear
          </button>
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
        </div>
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

      {attachments.length > 0 && (
        <div className="attachment-list" aria-label="Attached files">
          {attachments.map((item, index) => (
            <span key={`${item.name}-${index}`} className="attachment-chip">
              <span className="attachment-kind">{item.kind}</span>
              {item.name}
              <small>
                {formatBytes(item.size)} · {item.chars.toLocaleString()} chars
                {item.truncated ? " · truncated" : ""}
              </small>
              <button
                type="button"
                aria-label={`Remove ${item.name}`}
                onClick={() => setAttachments((current) => current.filter((_, i) => i !== index))}
              >
                ×
              </button>
            </span>
          ))}
        </div>
      )}
      {attachmentBusy && (
        <p className="attachment-status" role="status">
          <span className="button-spinner" aria-hidden="true" /> Reading and extracting file…
        </p>
      )}
      {attachmentError && <p className="error">{attachmentError}</p>}
      {error && <p className="error">{error}</p>}

      <div className="composer">
        <input
          ref={fileInputRef}
          className="visually-hidden"
          type="file"
          multiple
          aria-label="Attach files"
          onChange={(event) => {
            if (event.target.files) void addFiles(event.target.files);
            event.target.value = "";
          }}
        />
        <button
          type="button"
          className="button attach-button"
          aria-label="Attach files"
          title="Attach files (or drag them into the chat)"
          disabled={busy || attachmentBusy}
          onClick={() => fileInputRef.current?.click()}
        >
          📎
        </button>
        <input
          aria-label="Message"
          value={input}
          placeholder="Ask JARVIS… (drop files here)"
          disabled={attachmentBusy}
          onChange={(event) => setInput(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.shiftKey) {
              event.preventDefault();
              void send();
            }
          }}
        />
        <button
          type="button"
          className="button primary"
          disabled={busy || attachmentBusy || (!input.trim() && attachments.length === 0)}
          onClick={() => void send()}
        >
          {busy && <span className="button-spinner" aria-hidden="true" />}
          {busy ? "Thinking…" : "Send"}
        </button>
      </div>
    </section>
  );
}
