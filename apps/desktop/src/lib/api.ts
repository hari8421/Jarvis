import { invoke } from "@tauri-apps/api/core";
import type {
  ActionResult,
  AttachmentContext,
  ChatMessage,
  ChatResponse,
  ModelsResponse,
  NewsItem,
  OkResult,
  PendingAction,
  PulseItem,
  Reminder,
  ScrapeResult,
  Settings,
  SystemInfo,
  Task,
} from "../types";

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  if (!isTauri()) {
    throw new Error("JARVIS desktop runtime is not available in this browser preview.");
  }
  // Tauri v2 maps Rust snake_case parameters to camelCase keys on the JS side.
  // Keep every key here camelCase or the command rejects it as "missing required key".
  return invoke<T>(command, args);
}

export const api = {
  chat(
    message: string,
    history: ChatMessage[],
    model?: string,
    attachments: AttachmentContext[] = [],
  ): Promise<ChatResponse> {
    return call("chat", {
      message,
      history,
      model: model ?? null,
      provider: null,
      attachments,
    });
  },
  analyzeAttachment(name: string, mime: string, dataBase64: string): Promise<AttachmentContext> {
    return call("analyze_attachment", { name, mime, dataBase64 });
  },
  listModels(): Promise<ModelsResponse> {
    return call("list_models");
  },
  listTasks(): Promise<Task[]> {
    return call("list_tasks");
  },
  createTask(
    title: string,
    notes?: string,
    dueAt?: string,
    recurrence?: string,
    execute?: boolean,
  ): Promise<Task> {
    const args: Record<string, unknown> = {
      title,
      notes: notes ?? null,
      dueAt: dueAt ?? null,
      recurrence: recurrence ?? null,
    };
    // Omitting execute lets Rust infer agent tasks from the title, which keeps
    // chat-created tasks and older clients working.
    if (execute !== undefined) args.execute = execute;
    return call("create_task", args);
  },
  completeTask(id: string): Promise<Task> {
    return call("complete_task", { id });
  },
  deleteTask(id: string): Promise<OkResult> {
    return call("delete_task", { id });
  },
  listReminders(): Promise<Reminder[]> {
    return call("list_reminders");
  },
  createReminder(title: string, remindAt?: string, recurrence?: string): Promise<Reminder> {
    return call("create_reminder", {
      title,
      remindAt: remindAt ?? null,
      recurrence: recurrence ?? null,
    });
  },
  deleteReminder(id: string): Promise<OkResult> {
    return call("delete_reminder", { id });
  },
  getNews(): Promise<NewsItem[]> {
    return call("get_news");
  },
  scrapeUrl(url: string): Promise<ScrapeResult> {
    return call("scrape_url", { url });
  },
  getPulse(): Promise<PulseItem | null> {
    return call("get_pulse");
  },
  pendingActions(): Promise<PendingAction[]> {
    return call("pending_actions");
  },
  approveAction(id: string): Promise<ActionResult> {
    return call("approve_action", { id });
  },
  denyAction(id: string): Promise<OkResult> {
    return call("deny_action", { id });
  },
  getSettings(): Promise<Settings> {
    return call("get_settings");
  },
  updateSettings(settings: Settings): Promise<Settings> {
    return call("update_settings", { settings });
  },
  getSystemInfo(): Promise<SystemInfo> {
    return call("get_system_info");
  },
  toggleDashboard(): Promise<boolean> {
    return call("toggle_dashboard");
  },
  quitApp(): Promise<void> {
    return call("quit_app");
  },
  testWalk(): Promise<OkResult> {
    return call("test_walk");
  },
};
