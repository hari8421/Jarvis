import type { PulseItem } from "../types";

export function formatRelative(iso: string, now: number = Date.now()): string {
  const timestamp = Date.parse(iso);
  if (Number.isNaN(timestamp)) return "unknown time";
  const seconds = Math.max(0, Math.round((now - timestamp) / 1000));
  if (seconds < 60) return "just now";
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h ago`;
  const days = Math.floor(hours / 24);
  return `${days}d ago`;
}

export function greeting(now: Date = new Date()): string {
  const hour = now.getHours();
  if (hour < 5) return "Working late. I'm here, sir.";
  if (hour < 12) return "Good morning. JARVIS online.";
  if (hour < 17) return "Good afternoon. Systems nominal.";
  if (hour < 22) return "Good evening. I'm at your service.";
  return "Good night. I'll keep watch.";
}

export function pulseHeadline(pulse: PulseItem | null): string {
  if (!pulse) return "JARVIS standing by";
  const firstLine = pulse.body.split("\n").find((line) => line.trim().length > 0) ?? pulse.title;
  return `${pulse.title} — ${firstLine}`.slice(0, 160);
}

export function formatDue(iso?: string, now: number = Date.now()): string {
  if (!iso) return "No due time";
  const timestamp = Date.parse(iso);
  if (Number.isNaN(timestamp)) return "Invalid due time";
  const date = new Date(timestamp);
  const time = date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  if (date.toDateString() === new Date(now).toDateString()) return `Due today ${time}`;
  return `Due ${date.toLocaleDateString([], { month: "short", day: "numeric" })} ${time}`;
}

export function toDateTimeLocal(date: Date): string {
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

export function schedulePreview(due?: string, recurrence?: string): string {
  const repeat = recurrence?.trim() ?? "";
  const when = due?.trim() ?? "";
  if (!when && !repeat) return "No schedule — it will be created now.";
  const readableWhen = when ? formatDue(when) : "";
  if (repeat && readableWhen) return `${readableWhen} · repeats ${repeat}`;
  if (repeat) return `Repeats ${repeat} starting now`;
  return readableWhen;
}

export function initials(name: string): string {
  return name
    .split(/[\s._-]+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((part) => part[0]?.toUpperCase() ?? "")
    .join("");
}
