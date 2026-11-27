import { useEffect, useState } from "react";
import { api } from "../lib/api";
import { formatRelative } from "../lib/format";
import type { PendingAction } from "../types";

interface Props {
  actions: PendingAction[];
  refresh: () => void;
}

export function ActionsPanel({ actions, refresh }: Props) {
  const [error, setError] = useState("");

  useEffect(() => {
    refresh();
  }, [refresh]);

  const resolve = async (id: string, approve: boolean) => {
    try {
      if (approve) await api.approveAction(id);
      else await api.denyAction(id);
      setError("");
      refresh();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    }
  };

  return (
    <section className="panel">
      <header className="panel-head">
        <div>
          <h2>Approvals</h2>
          <p>Mutating tools wait for your consent</p>
        </div>
      </header>
      <ul className="list">
        {actions.length === 0 && <li className="empty">Nothing awaiting approval.</li>}
        {actions.map((action) => (
          <li key={action.id} className="action-card">
            <div className="action-main">
              <span className="tool-tag">{action.tool}</span>
              <p>{action.description}</p>
              <small>Expires {formatRelative(action.expires_at)}</small>
            </div>
            <div className="action-buttons">
              <button type="button" className="button primary" onClick={() => void resolve(action.id, true)}>
                Approve
              </button>
              <button type="button" className="button" onClick={() => void resolve(action.id, false)}>
                Deny
              </button>
            </div>
          </li>
        ))}
      </ul>
      {error && <p className="error">{error}</p>}
    </section>
  );
}
