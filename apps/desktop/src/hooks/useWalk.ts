import { useCallback, useState } from "react";
import type { WalkEvent } from "../types";
import { useTauriEvent } from "./useTauriEvent";

/** Queues walking cues from due reminders and scheduled tasks. */
export function useWalk(maxQueue = 8): { current: WalkEvent | null; dismiss: () => void } {
  const [queue, setQueue] = useState<WalkEvent[]>([]);

  const onWalk = useCallback(
    (event: WalkEvent) => {
      setQueue((current) => [...current, event].slice(-maxQueue));
    },
    [maxQueue],
  );
  useTauriEvent<WalkEvent>("jarvis-walk", onWalk);

  const dismiss = useCallback(() => {
    setQueue((current) => current.slice(1));
  }, []);

  return { current: queue[0] ?? null, dismiss };
}
