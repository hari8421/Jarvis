import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());

vi.mock("@tauri-apps/api/core", () => ({ invoke }));

import { api } from "./api";

describe("Tauri command arguments", () => {
  beforeEach(() => {
    vi.stubGlobal("window", { __TAURI_INTERNALS__: {} });
    invoke.mockReset();
    invoke.mockResolvedValue(undefined);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("uses the camelCase key Tauri expects for attachment data", async () => {
    await api.analyzeAttachment("report.pdf", "application/pdf", "QUJD");

    expect(invoke).toHaveBeenCalledWith("analyze_attachment", {
      name: "report.pdf",
      mime: "application/pdf",
      dataBase64: "QUJD",
    });
  });

  it("invokes delete commands with the id key", async () => {
    await api.deleteTask("task-1");
    expect(invoke).toHaveBeenLastCalledWith("delete_task", { id: "task-1" });

    await api.deleteReminder("reminder-1");
    expect(invoke).toHaveBeenLastCalledWith("delete_reminder", { id: "reminder-1" });
  });

  it("uses camelCase keys for schedule arguments too", async () => {
    await api.createTask("Review", undefined, "2026-11-28T15:00", "every 5 minutes");

    expect(invoke).toHaveBeenLastCalledWith("create_task", {
      title: "Review",
      notes: null,
      dueAt: "2026-11-28T15:00",
      recurrence: "every 5 minutes",
    });

    await api.createTask("Research stocks", undefined, undefined, "every 5 minutes", true);

    expect(invoke).toHaveBeenLastCalledWith("create_task", {
      title: "Research stocks",
      notes: null,
      dueAt: null,
      recurrence: "every 5 minutes",
      execute: true,
    });

    await api.createReminder("Hydrate", "2026-11-28T15:00", "hourly");

    expect(invoke).toHaveBeenLastCalledWith("create_reminder", {
      title: "Hydrate",
      remindAt: "2026-11-28T15:00",
      recurrence: "hourly",
    });
  });
});
