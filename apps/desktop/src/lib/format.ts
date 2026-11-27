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

export function initials(name: string): string {
  return name
    .split(/[\s._-]+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((part) => part[0]?.toUpperCase() ?? "")
    .join("");
}
