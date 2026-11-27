import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { BottomDock } from "./components/BottomDock";
import { Dashboard } from "./components/Dashboard";
import { isTauri } from "./lib/api";

export default function App() {
  const [label, setLabel] = useState<string | null>(isTauri() ? null : "main");

  useEffect(() => {
    if (!isTauri()) return;
    setLabel(getCurrentWindow().label);
  }, []);

  if (!label) return null;
  return label === "dock" ? <BottomDock /> : <Dashboard />;
}
