import { useEffect } from "react";
import avatar from "../assets/jarvis-avatar.png";
import type { WalkEvent } from "../types";

interface Props {
  event: WalkEvent | null;
  onDone: () => void;
}

// Keep in sync with the `walk-across` CSS animation duration.
const WALK_MS = 11_000;

const LABELS: Record<WalkEvent["kind"], string> = {
  reminder: "REMINDER",
  task: "SCHEDULED TASK",
  test: "WALK TEST",
};

export function WalkingAvatar({ event, onDone }: Props) {
  const eventId = event?.id;

  useEffect(() => {
    if (!eventId) return;
    const timer = window.setTimeout(onDone, WALK_MS);
    return () => window.clearTimeout(timer);
  }, [eventId, onDone]);

  if (!event) return null;

  return (
    <div className="walk-lane" aria-live="polite">
      <div className="walk-travel" key={event.id}>
        <div className="walk-bubble">
          <span className="walk-tag">{LABELS[event.kind]}</span>
          <strong>{event.title}</strong>
          <span className="walk-message">{event.message}</span>
        </div>
        <div className="walk-figure">
          <span className="walk-aura" aria-hidden="true" />
          <img src={avatar} alt="" />
          <span className="walk-trail" aria-hidden="true" />
          <span className="walk-shadow" />
        </div>
      </div>
    </div>
  );
}
