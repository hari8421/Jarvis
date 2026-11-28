import { useEffect, useState } from "react";
import { api } from "../lib/api";
import type { ModelsResponse, Settings, SystemInfo } from "../types";

const DEFAULTS: Required<Settings> = {
  provider: "auto",
  ollama_base_url: "http://127.0.0.1:11434",
  lm_studio_base_url: "http://127.0.0.1:1234",
  model: "",
  pulse_seconds: 60,
  notifications: true,
  sound_enabled: true,
  autostart: true,
  bridge_port: 17890,
  bridge_expose_lan: false,
  bridge_token: "",
};

const EMPTY_MODELS: ModelsResponse = { provider: "none", models: [] };

export function SettingsPanel() {
  const [settings, setSettings] = useState<Required<Settings>>(DEFAULTS);
  const [models, setModels] = useState<ModelsResponse>(EMPTY_MODELS);
  const [system, setSystem] = useState<SystemInfo | null>(null);
  const [status, setStatus] = useState("");
  const [open, setOpen] = useState(false);

  const refreshModels = () => {
    api.listModels().then(setModels).catch(() => setModels(EMPTY_MODELS));
  };

  useEffect(() => {
    api
      .getSettings()
      .then((value) => setSettings({ ...DEFAULTS, ...value }))
      .catch((reason) => setStatus(reason instanceof Error ? reason.message : String(reason)));
    refreshModels();
    api.getSystemInfo().then(setSystem).catch(() => setSystem(null));
  }, []);

  const patch = <K extends keyof Required<Settings>>(key: K, value: Required<Settings>[K]) => {
    setSettings((current) => ({ ...current, [key]: value }));
  };

  const save = async () => {
    try {
      const saved = await api.updateSettings(settings);
      setSettings({ ...DEFAULTS, ...saved });
      setStatus("Settings saved");
      refreshModels();
    } catch (reason) {
      setStatus(reason instanceof Error ? reason.message : String(reason));
    }
  };

  const loaded = models.models.find((model) => model.loaded);

  return (
    <section className={`panel settings-panel${open ? " is-open" : ""}`}>
      <header className="panel-head">
        <div>
          <h2>Settings</h2>
          <p>{open ? "Local model, bridge and walking avatar" : "Click to configure model, bridge and avatar"}</p>
        </div>
        <button
          type="button"
          className="chip"
          aria-expanded={open}
          aria-controls="jarvis-settings-body"
          onClick={() => setOpen((current) => !current)}
        >
          <span className={`chevron${open ? " is-open" : ""}`} aria-hidden="true">
            ⌄
          </span>
          {open ? "Collapse" : "Expand"}
        </button>
      </header>

      {open && (
        <div id="jarvis-settings-body" className="settings-body">
          <div className="settings-grid">
            <label>
              Provider
              <select
                className="select"
                value={settings.provider}
                onChange={(event) => patch("provider", event.target.value as NonNullable<Settings["provider"]>)}
              >
                <option value="auto">Auto detect</option>
                <option value="ollama">Ollama</option>
                <option value="lm_studio">LM Studio</option>
              </select>
            </label>
            <label>
              Pulse (seconds)
              <input
                type="number"
                min={5}
                max={3600}
                value={settings.pulse_seconds}
                onChange={(event) => patch("pulse_seconds", Number(event.target.value))}
              />
            </label>
            <label className="wide">
              Ollama URL
              <input
                value={settings.ollama_base_url}
                onChange={(event) => patch("ollama_base_url", event.target.value)}
              />
            </label>
            <label className="wide">
              LM Studio URL
              <input
                value={settings.lm_studio_base_url}
                onChange={(event) => patch("lm_studio_base_url", event.target.value)}
              />
            </label>
            <label>
              Bridge port
              <input
                type="number"
                min={1024}
                max={65535}
                value={settings.bridge_port}
                onChange={(event) => patch("bridge_port", Number(event.target.value))}
              />
            </label>
            <label>
              Model override
              <select
                className="select"
                value={settings.model}
                onChange={(event) => patch("model", event.target.value)}
              >
                <option value="">Auto (loaded model)</option>
                {models.models.map((entry) => (
                  <option key={`${entry.provider}-${entry.id}`} value={entry.id}>
                    {entry.name}
                    {entry.loaded ? " · loaded" : ""}
                  </option>
                ))}
              </select>
            </label>
            <label className="toggle">
              <input
                type="checkbox"
                checked={settings.notifications}
                onChange={(event) => patch("notifications", event.target.checked)}
              />
              Notifications
            </label>
            <label className="toggle">
              <input
                type="checkbox"
                checked={settings.sound_enabled}
                onChange={(event) => patch("sound_enabled", event.target.checked)}
              />
              Notification sound
            </label>
            <label className="toggle">
              <input
                type="checkbox"
                checked={settings.autostart}
                onChange={(event) => patch("autostart", event.target.checked)}
              />
              Start with system
            </label>
            <label className="toggle">
              <input
                type="checkbox"
                checked={settings.bridge_expose_lan}
                onChange={(event) => patch("bridge_expose_lan", event.target.checked)}
              />
              Expose bridge on LAN
            </label>
            {settings.bridge_expose_lan && (
              <label className="wide">
                Bridge pairing token
                <input
                  readOnly
                  value={settings.bridge_token}
                  title="Copy this token into the Android companion when LAN access is enabled"
                />
              </label>
            )}
          </div>
          <div className="settings-footer">
            <button type="button" className="button primary" onClick={() => void save()}>
              Save settings
            </button>
            <button
              type="button"
              className="chip"
              onClick={() => {
                void api.testWalk().catch((reason) => setStatus(String(reason)));
              }}
            >
              Test walk
            </button>
            <button type="button" className="chip" onClick={refreshModels}>
              Refresh models
            </button>
            <span className="hint">{status}</span>
          </div>
          <p className="hint">
            Detected provider: {models.provider}
            {loaded ? ` · Loaded model: ${loaded.id}` : ""}
            {" · Reminders and due tasks make the avatar walk across the bottom dock."}
            {" · Restart the desktop app after changing the bridge port or LAN exposure."}
            {settings.bridge_expose_lan &&
              " · LAN clients must send Authorization: Bearer <pairing token>."}
          </p>
          {system && (
            <p className="hint">
              {system.os} · {system.arch} · {system.hostname}
              {system.memory_mb ? ` · ${Math.round(system.memory_mb / 1024)} GB` : ""}
            </p>
          )}
        </div>
      )}
    </section>
  );
}
