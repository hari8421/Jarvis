import { useCallback, useEffect, useState } from "react";
import avatar from "../assets/jarvis-avatar.png";
import { usePulse } from "../hooks/usePulse";
import { useTauriEvent } from "../hooks/useTauriEvent";
import { api } from "../lib/api";
import { pulseHeadline } from "../lib/format";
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
          <img src={avatar} alt="" />
          <div>
            <h1>JARVIS</h1>
            <span>Local-first assistant</span>
          </div>
        </div>
        <div className="head-pulse">{pulseHeadline(pulse)}</div>
        <button type="button" className="chip" onClick={hide}>
          Hide
        </button>
      </header>

      <div className="dashboard-grid">
        <ChatPanel onActionsChanged={refreshActions} />
        <TasksPanel />
        <ActionsPanel actions={actions} refresh={refreshActions} />
        <RemindersPanel />
        <NewsPanel />
        <SettingsPanel />
      </div>
    </main>
  );
}
