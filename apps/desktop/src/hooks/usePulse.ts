import { useCallback, useEffect, useState } from "react";
import { api } from "../lib/api";
import type { PulseItem } from "../types";
import { useTauriEvent } from "./useTauriEvent";

export function usePulse(): PulseItem | null {
  const [pulse, setPulse] = useState<PulseItem | null>(null);

  useEffect(() => {
    api
      .getPulse()
      .then(setPulse)
      .catch((error) => console.error("[jarvis] pulse load failed", error));
  }, []);

  const onPulse = useCallback((incoming: PulseItem) => setPulse(incoming), []);
  useTauriEvent<PulseItem>("jarvis-pulse", onPulse);

  return pulse;
}
