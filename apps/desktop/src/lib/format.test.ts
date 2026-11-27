import { describe, expect, it } from "vitest";
import { formatDue, formatRelative, pulseHeadline } from "./format";

describe("format helpers", () => {
  it("formats relative time in compact form", () => {
    const now = Date.parse("2026-01-01T12:05:00Z");
    expect(formatRelative("2026-01-01T12:04:30Z", now)).toBe("just now");
    expect(formatRelative("2026-01-01T11:05:00Z", now)).toBe("1h ago");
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
});
