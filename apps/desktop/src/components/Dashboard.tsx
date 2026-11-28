import { useCallback, useEffect, useState } from "react";
import avatar from "../assets/jarvis-cinematic.jpg";
import { usePulse } from "../hooks/usePulse";
import { useTauriEvent } from "../hooks/useTauriEvent";
import { api } from "../lib/api";
import { greeting, pulseHeadline } from "../lib/format";
import type { PendingAction } from "../types";
import { ActionsPanel } from "./ActionsPanel";
import { ChatPanel } from "./ChatPanel";
import { NewsPanel } from "./NewsPanel";
import { RemindersPanel } from "./RemindersPanel";
import { SettingsPanel } from "./SettingsPanel";
import { TasksPanel } from "./TasksPanel";

export function Dashboard() {
  const [actions, setActions] = useState<PendingAction[]>([]);
  const pulse = usePulse();

  const refreshActions = useCallback(() => {
    api
      .pendingActions()
      .then(setActions)
      .catch((error) => console.error("[jarvis] action load failed", error));
  }, []);

  useEffect(refreshActions, [refreshActions]);
  useTauriEvent<PendingAction[]>("jarvis-actions", refreshActions);

  const hide = () => {
    void api.toggleDashboard();
  };

  return (
    <main className="dashboard-shell">
      <header className="dashboard-head glass">
        <div className="brand">
          <div className="brand-avatar">
            <img src={avatar} alt="" />
            <span className="brand-orbit" aria-hidden="true" />
          </div>
          <div>
            <span className="eyebrow">Local-first assistant</span>
            <h1>JARVIS</h1>
            <p className="brand-greeting">{greeting()}</p>
          </div>
        </div>
        <div className="head-status">
          <span className="status-pill"><i /> Online</span>
          <span className="head-pulse">{pulseHeadline(pulse)}</span>
        </div>
        <button type="button" className="chip chip-quiet" onClick={hide}>
          Hide
        </button>
      </header>

      <div className="dashboard-grid">
        <div className="primary-column">
          <ChatPanel onActionsChanged={refreshActions} />
        </div>
        <div className="secondary-column">
          <ActionsPanel actions={actions} refresh={refreshActions} />
          <TasksPanel />
          <RemindersPanel />
          <NewsPanel />
          <SettingsPanel />
        </div>
      </div>
    </main>
  );
}
