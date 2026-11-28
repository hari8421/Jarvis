import { useEffect, useRef } from "react";
import { listen } from "@tauri-apps/api/event";
import { isTauri } from "../lib/api";

export function useTauriEvent<T>(event: string, handler: (payload: T) => void): void {
  const handlerRef = useRef(handler);
  handlerRef.current = handler;

  useEffect(() => {
    if (!isTauri()) {
      // Browser previews can simulate Tauri events with a custom DOM event.
      const browserHandler = (incoming: Event) => {
        handlerRef.current((incoming as CustomEvent<T>).detail);
      };
      window.addEventListener(`jarvis:${event}`, browserHandler);
      return () => window.removeEventListener(`jarvis:${event}`, browserHandler);
    }
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    listen<T>(event, (incoming) => handlerRef.current(incoming.payload)).then(
      (dispose) => {
        if (cancelled) dispose();
        else unlisten = dispose;
      },
      (error) => console.error(`[jarvis] failed to listen for ${event}`, error),
    );
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [event]);
}
