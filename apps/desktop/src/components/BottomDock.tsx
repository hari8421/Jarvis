import { useCallback, useEffect, useState } from "react";
import avatar from "../assets/jarvis-cinematic.jpg";
import { usePulse } from "../hooks/usePulse";
import { useTauriEvent } from "../hooks/useTauriEvent";
import { useWalk } from "../hooks/useWalk";
import { api } from "../lib/api";
import { greeting, pulseHeadline } from "../lib/format";
import type { PendingAction } from "../types";
import { WalkingAvatar } from "./WalkingAvatar";

export function BottomDock() {
  const pulse = usePulse();
  const { current: walk, dismiss } = useWalk();
  const [actionCount, setActionCount] = useState(0);
  const [notice, setNotice] = useState("");
  const [showGreeting, setShowGreeting] = useState(true);

  useEffect(() => {
    const timer = window.setTimeout(() => setShowGreeting(false), 7000);
    return () => window.clearTimeout(timer);
  }, []);

  useEffect(() => {
    api
      .pendingActions()
      .then((actions) => setActionCount(actions.length))
      .catch(() => setActionCount(0));
  }, []);

  const onActions = useCallback((actions: PendingAction[]) => {
    setActionCount(actions.length);
  }, []);
  useTauriEvent<PendingAction[]>("jarvis-actions", onActions);

  const openDashboard = async () => {
    try {
      await api.toggleDashboard();
      setNotice("");
    } catch (error) {
      setNotice(error instanceof Error ? error.message : String(error));
    }
  };

  const headline = notice
    || (walk ? `${walk.title}: ${walk.message}` : showGreeting ? greeting() : pulseHeadline(pulse));

  return (
    <div className="dock-shell" data-tauri-drag-region>
      <WalkingAvatar event={walk} onDone={dismiss} />
      <div className="dock glass">
        <span className={`dock-avatar-wrap${walk ? " is-alert" : ""}`}>
          <img
            className={walk ? "dock-avatar is-walking" : "dock-avatar"}
            src={avatar}
            alt="JARVIS"
          />
          <span className="avatar-scan" aria-hidden="true" />
        </span>
        <div className="dock-copy">
          <div className="dock-title">
            JARVIS <span className={walk ? "status-dot alert" : "status-dot"} />
          </div>
          <div className="dock-pulse" title={headline}>
            {headline}
          </div>
        </div>
        {actionCount > 0 && (
          <button className="chip chip-warn" type="button" onClick={openDashboard}>
            {actionCount} action{actionCount === 1 ? "" : "s"} to review
          </button>
        )}
        <button className="chip chip-primary" type="button" onClick={openDashboard}>
          Open Dashboard
        </button>
      </div>
    </div>
  );
}
