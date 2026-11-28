import { describe, expect, it } from "vitest";
import {
  formatDue,
  formatRelative,
  greeting,
  looksLikeAgentPrompt,
  pulseHeadline,
  recurrenceHint,
  schedulePreview,
  toDateTimeLocal,
} from "./format";

describe("format helpers", () => {
  it("formats relative time in compact form", () => {
    const now = Date.parse("2026-01-01T12:05:00Z");
    expect(formatRelative("2026-01-01T12:04:30Z", now)).toBe("just now");
    expect(formatRelative("2026-01-01T11:05:00Z", now)).toBe("1h ago");
  });

  it("recognizes request-style tasks as agent tasks", () => {
    expect(
      looksLikeAgentPrompt("can you get me the best stocks to buy in India every 2 mins"),
    ).toBe(true);
    expect(looksLikeAgentPrompt("What is the weather?")).toBe(true);
    expect(looksLikeAgentPrompt("Buy milk")).toBe(false);
  });

  it("greets by time of day", () => {
    expect(greeting(new Date(2026, 0, 1, 8))).toBe("Good morning. JARVIS online.");
    expect(greeting(new Date(2026, 0, 1, 19))).toBe("Good evening. I'm at your service.");
  });

  it("builds a short dock headline from a pulse", () => {
    expect(
      pulseHeadline({
        kind: "system",
        title: "JARVIS pulse",
        body: "Fresh context gathered\nOpen tasks: 2",
      }),
    ).toBe("JARVIS pulse — Fresh context gathered");
    expect(pulseHeadline(null)).toBe("JARVIS standing by");
  });

  it("describes a scheduled due time", () => {
    const now = Date.parse("2026-01-01T09:00:00Z");
    expect(formatDue(undefined)).toBe("No due time");
    expect(formatDue("nonsense")).toBe("Invalid due time");
    expect(formatDue("2026-01-01T10:30:00Z", now)).toMatch(/^Due /);
  });

  it("formats datetime-local values and previews schedules", () => {
    expect(toDateTimeLocal(new Date(2026, 0, 1, 9, 5))).toBe("2026-01-01T09:05");
    expect(schedulePreview("", "")).toBe("No schedule — it will be created now.");
    expect(schedulePreview("", "every hour")).toBe("Repeats every hour starting now");
    expect(schedulePreview("2026-01-01T10:30", "daily")).toContain("repeats daily");
  });

  it("gives a helpful hint for repeat phrases instead of failing silently", () => {
    expect(recurrenceHint("every 15mins")).toBeNull();
    expect(recurrenceHint("Every 5M.")).toBeNull();
    expect(recurrenceHint("repeat every 10 minutes")).toBeNull();
    expect(recurrenceHint("everyday")).toBeNull();
    expect(recurrenceHint("15mins")).toBeNull();
    expect(recurrenceHint("")).toBeNull();
    expect(recurrenceHint("every 15mins blah")).toContain("Try \"every 15 minutes\"");
  });
});
