// Types mirror packages/contracts/openapi.yaml (snake_case wire format).

export type ProviderKind = "auto" | "ollama" | "lm_studio" | "none";
export type ChatRole = "user" | "assistant" | "system" | "tool";
export type PulseKind = "task" | "learning" | "news" | "system" | "idle";

export interface Health {
  status: "ok";
  version: string;
}

export interface ModelInfo {
  id: string;
  provider: "ollama" | "lm_studio";
  name: string;
  size?: string;
  loaded?: boolean;
}

export interface ModelsResponse {
  provider: ProviderKind;
  models: ModelInfo[];
}

export interface ChatMessage {
  role: ChatRole;
  content: string;
}

export interface ChatRequest {
  messages: ChatMessage[];
  model?: string;
  provider?: ProviderKind;
  attachments?: AttachmentContext[];
}

export interface ActionRequired {
  id: string;
  tool: string;
  description: string;
}

export interface AttachmentContext {
  name: string;
  kind: string;
  mime: string;
  size: number;
  chars: number;
  truncated: boolean;
  content: string;
}

export interface ChatResponse {
  message: ChatMessage;
  action_required: ActionRequired | null;
  model?: string;
  provider?: string;
}

export interface Task {
  id: string;
  title: string;
  notes?: string;
  due_at?: string;
  recurrence?: string;
  completed: boolean;
  created_at: string;
  execute: boolean;
  last_run_at?: string;
  last_output?: string;
  last_error?: string;
}

export interface TaskRun {
  task_id: string;
  title: string;
  output: string;
  error?: string;
  ran_at: number;
}

export interface CreateTaskRequest {
  title: string;
  notes?: string;
  due_at?: string;
  recurrence?: string;
  execute?: boolean;
}

export interface Reminder {
  id: string;
  task_id?: string;
  title: string;
  remind_at: string;
  recurrence?: string;
  delivered: boolean;
}

export interface CreateReminderRequest {
  title: string;
  remind_at?: string;
  recurrence?: string;
  task_id?: string;
}

export interface NewsItem {
  title: string;
  url: string;
  score?: number;
  age_hours?: number;
  source?: string;
}

export interface ScrapeResult {
  url: string;
  final_url?: string;
  title?: string;
  description?: string;
  text: string;
  truncated?: boolean;
}

export interface PulseItem {
  kind: PulseKind;
  title: string;
  body: string;
  action_label?: string;
}

export interface WalkEvent {
  id: string;
  kind: "reminder" | "task" | "test";
  title: string;
  message: string;
  due_at?: number;
  created_at: number;
}

export interface PendingAction {
  id: string;
  tool: string;
  args: Record<string, unknown>;
  description: string;
  expires_at: string;
}

export interface ActionResult {
  ok: boolean;
  message: string;
}

export interface OkResult {
  ok: boolean;
}

export interface Settings {
  provider?: ProviderKind;
  ollama_base_url?: string;
  lm_studio_base_url?: string;
  model?: string;
  pulse_seconds?: number;
  notifications?: boolean;
  sound_enabled?: boolean;
  autostart?: boolean;
  bridge_port?: number;
  bridge_expose_lan?: boolean;
  bridge_token?: string;
}

export interface SystemInfo {
  os: string;
  arch: string;
  hostname: string;
  memory_mb?: number;
}

export interface BridgeError {
  error: string;
}
