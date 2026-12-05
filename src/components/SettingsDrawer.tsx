import React, { useState } from "react";
import { ArrowLeft, Plus, RotateCcw, Sliders, Trash2, X } from "lucide-react";
import { AppConfig, DockPosition, GlassPreset, QuickApp } from "../types";

interface SettingsPanelProps {
  config: AppConfig;
  onUpdate: (patch: Partial<AppConfig>) => void;
  onReset: () => void;
  onBack: () => void;
  onCloseAll: () => void;
  onFocusInput: (focusable: boolean) => void;
}

const ACCENT_PALETTE = [
  "#38bdf8",
  "#60a5fa",
  "#a78bfa",
  "#f472b6",
  "#34d399",
  "#fb923c",
  "#facc15",
  "#ffffff",
];

const GLASS_PRESETS: { id: GlassPreset; label: string }[] = [
  { id: "liquid", label: "Liquid iOS" },
  { id: "crystal", label: "Crystal" },
  { id: "frosted", label: "Frosted" },
  { id: "smoked", label: "Smoked" },
];

export const SettingsDrawer: React.FC<SettingsPanelProps> = ({
  config,
  onUpdate,
  onReset,
  onBack,
  onCloseAll,
  onFocusInput,
}) => {
  const [section, setSection] = useState<"glass" | "dock" | "island" | "apps">("glass");
  const [appName, setAppName] = useState("");
  const [appTarget, setAppTarget] = useState("");

  const handleAddApp = () => {
    const name = appName.trim();
    const target = appTarget.trim();
    if (!name || !target) return;
    const newApp: QuickApp = {
      id: `app-${Date.now()}`,
      name,
      target,
      icon: target.startsWith("http") ? "globe" : "rocket",
      color: config.accentColor,
    };
    onUpdate({ quickApps: [...config.quickApps, newApp] });
    setAppName("");
    setAppTarget("");
  };

  const handleRemoveApp = (id: string) => {
    onUpdate({ quickApps: config.quickApps.filter((a) => a.id !== id) });
  };

  return (
    <div className="studio-layout">
      {/* Row 1: Clean Title + Actions (zero overlap!) */}
      <div className="studio-top-row">
        <div className="studio-title-group">
          <button className="icon-glass-btn" onClick={onBack} title="Back to Island">
            <ArrowLeft size={13} />
          </button>
          <div className="settings-title">
            <Sliders size={14} style={{ color: "var(--accent)" }} />
            <span>Dynamic Rust Studio</span>
          </div>
        </div>
        <button className="icon-glass-btn" onClick={onCloseAll} title="Collapse Island">
          <X size={14} />
        </button>
      </div>

      {/* Row 2: Dedicated Full-Width Section Switcher */}
      <div className="studio-nav-bar">
        {(
          [
            { id: "glass", label: "Glass" },
            { id: "dock", label: "Taskbar Dock" },
            { id: "island", label: "Island" },
            { id: "apps", label: "Pinned Apps" },
          ] as const
        ).map((tab) => (
          <button
            key={tab.id}
            className={`studio-nav-pill ${section === tab.id ? "active" : ""}`}
            onClick={() => setSection(tab.id)}
          >
            {tab.label}
          </button>
        ))}
      </div>

      {/* Scrollable Content */}
      <div className="settings-scroll">
        {section === "glass" && (
          <>
            <div className="preset-grid">
              {GLASS_PRESETS.map((p) => (
                <button
                  key={p.id}
                  className={`preset-card ${config.glassPreset === p.id ? "active" : ""}`}
                  onClick={() => onUpdate({ glassPreset: p.id })}
                >
                  {p.label}
                </button>
              ))}
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Glass Tint Opacity</strong>
                <span>Translucency balance ({Math.round(config.glassOpacity * 100)}%)</span>
              </div>
              <div className="setting-control" style={{ width: 150 }}>
                <input
                  type="range"
                  className="glass-slider"
                  min={20}
                  max={85}
                  value={Math.round(config.glassOpacity * 100)}
                  onChange={(e) =>
                    onUpdate({ glassOpacity: Number(e.target.value) / 100 })
                  }
                />
              </div>
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Specular Rim & Sheen</strong>
                <span>Glass border highlight ({Math.round(config.specularIntensity * 100)}%)</span>
              </div>
              <div className="setting-control" style={{ width: 150 }}>
                <input
                  type="range"
                  className="glass-slider"
                  min={0}
                  max={100}
                  value={Math.round(config.specularIntensity * 100)}
                  onChange={(e) =>
                    onUpdate({ specularIntensity: Number(e.target.value) / 100 })
                  }
                />
              </div>
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Ambient Album Glow</strong>
                <span>Tint glass subtly using active YouTube / Spotify artwork</span>
              </div>
              <button
                className={`toggle-switch ${config.ambientGlow ? "on" : ""}`}
                onClick={() => onUpdate({ ambientGlow: !config.ambientGlow })}
              />
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Accent Color</strong>
                <span>Active dots, visualizer & controls</span>
              </div>
              <div className="color-dots">
                {ACCENT_PALETTE.map((hex) => (
                  <button
                    key={hex}
                    className={`color-dot ${config.accentColor === hex ? "active" : ""}`}
                    style={{ background: hex }}
                    onClick={() => onUpdate({ accentColor: hex })}
                  />
                ))}
              </div>
            </div>
          </>
        )}

        {section === "dock" && (
          <>
            <div className="setting-row">
              <div className="setting-label">
                <strong>Enable macOS Liquid Glass Taskbar</strong>
                <span>Floating bottom taskbar with Start, Search & System Tray</span>
              </div>
              <button
                className={`toggle-switch ${config.enableDock ? "on" : ""}`}
                onClick={() => onUpdate({ enableDock: !config.enableDock })}
              />
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Hide Windows Native Taskbar</strong>
                <span>Hide Shell_TrayWnd completely (auto-restores on Quit)</span>
              </div>
              <button
                className={`toggle-switch ${config.autoHideWinTaskbar ? "on" : ""}`}
                onClick={() =>
                  onUpdate({ autoHideWinTaskbar: !config.autoHideWinTaskbar })
                }
              />
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Show Running Windows Apps</strong>
                <span>Keep open app icons in stable fixed order</span>
              </div>
              <button
                className={`toggle-switch ${config.dockShowRunningApps ? "on" : ""}`}
                onClick={() =>
                  onUpdate({ dockShowRunningApps: !config.dockShowRunningApps })
                }
              />
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>System Tray & Mini-Media on Dock</strong>
                <span>Hidden icons (^), VIE/ENG, Network, Volume, Battery & Clock</span>
              </div>
              <button
                className={`toggle-switch ${config.dockShowDynamicPill ? "on" : ""}`}
                onClick={() =>
                  onUpdate({ dockShowDynamicPill: !config.dockShowDynamicPill })
                }
              />
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Dock Icon Size</strong>
                <span>Adjust app tile size ({config.dockIconSize}px)</span>
              </div>
              <div className="setting-control" style={{ width: 150 }}>
                <input
                  type="range"
                  className="glass-slider"
                  min={36}
                  max={56}
                  value={config.dockIconSize}
                  onChange={(e) => onUpdate({ dockIconSize: Number(e.target.value) })}
                />
              </div>
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Hover Magnification</strong>
                <span>Smooth wave zoom ({config.dockMagnification.toFixed(2)}x)</span>
              </div>
              <div className="setting-control" style={{ width: 150 }}>
                <input
                  type="range"
                  className="glass-slider"
                  min={100}
                  max={155}
                  value={Math.round(config.dockMagnification * 100)}
                  onChange={(e) =>
                    onUpdate({ dockMagnification: Number(e.target.value) / 100 })
                  }
                />
              </div>
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Bottom Margin Offset</strong>
                <span>Distance from bottom edge ({config.dockBottomOffset}px)</span>
              </div>
              <div className="setting-control" style={{ width: 150 }}>
                <input
                  type="range"
                  className="glass-slider"
                  min={4}
                  max={64}
                  value={config.dockBottomOffset}
                  onChange={(e) =>
                    onUpdate({ dockBottomOffset: Number(e.target.value) })
                  }
                />
              </div>
            </div>
          </>
        )}

        {section === "island" && (
          <>
            <div className="setting-row">
              <div className="setting-label">
                <strong>Island Alignment</strong>
                <span>Top screen edge alignment</span>
              </div>
              <div className="settings-nav">
                {(
                  [
                    { id: "top-left", label: "Left" },
                    { id: "top-center", label: "Center" },
                    { id: "top-right", label: "Right" },
                  ] as { id: DockPosition; label: string }[]
                ).map((pos) => (
                  <button
                    key={pos.id}
                    className={`settings-nav-btn ${config.dockPosition === pos.id ? "active" : ""}`}
                    onClick={() => onUpdate({ dockPosition: pos.id })}
                  >
                    {pos.label}
                  </button>
                ))}
              </div>
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Hover to Auto-Open</strong>
                <span>Liquid-morph open when cursor rests over pill</span>
              </div>
              <button
                className={`toggle-switch ${config.hoverToOpen ? "on" : ""}`}
                onClick={() => onUpdate({ hoverToOpen: !config.hoverToOpen })}
              />
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Auto-Collapse Delay</strong>
                <span>
                  {config.autoCollapseMs === 0
                    ? "Manual collapse only"
                    : `${(config.autoCollapseMs / 1000).toFixed(1)}s after mouse leaves`}
                </span>
              </div>
              <div className="setting-control" style={{ width: 150 }}>
                <input
                  type="range"
                  className="glass-slider"
                  min={0}
                  max={6000}
                  step={200}
                  value={config.autoCollapseMs}
                  onChange={(e) => onUpdate({ autoCollapseMs: Number(e.target.value) })}
                />
              </div>
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Top Edge Offset</strong>
                <span>Distance from top bezel ({config.topOffset}px)</span>
              </div>
              <div className="setting-control" style={{ width: 150 }}>
                <input
                  type="range"
                  className="glass-slider"
                  min={0}
                  max={60}
                  value={config.topOffset}
                  onChange={(e) => onUpdate({ topOffset: Number(e.target.value) })}
                />
              </div>
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Island Scale</strong>
                <span>Resize capsule ({Math.round(config.scale * 100)}%)</span>
              </div>
              <div className="setting-control" style={{ width: 150 }}>
                <input
                  type="range"
                  className="glass-slider"
                  min={85}
                  max={115}
                  value={Math.round(config.scale * 100)}
                  onChange={(e) => onUpdate({ scale: Number(e.target.value) / 100 })}
                />
              </div>
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Idle Clock & 24h Format</strong>
                <span>Display live time in collapsed pill</span>
              </div>
              <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                <button
                  className={`settings-nav-btn ${config.clock24h ? "active" : ""}`}
                  onClick={() => onUpdate({ clock24h: !config.clock24h })}
                >
                  {config.clock24h ? "24h" : "12h"}
                </button>
                <button
                  className={`toggle-switch ${config.showClock ? "on" : ""}`}
                  onClick={() => onUpdate({ showClock: !config.showClock })}
                />
              </div>
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>CPU & RAM Telemetry</strong>
                <span>Show live load inside collapsed pill</span>
              </div>
              <button
                className={`toggle-switch ${config.showSysStats ? "on" : ""}`}
                onClick={() => onUpdate({ showSysStats: !config.showSysStats })}
              />
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Reset All Settings</strong>
                <span>Restore default Dynamic Rust configuration</span>
              </div>
              <button className="danger-pill-btn" onClick={onReset}>
                <RotateCcw size={12} style={{ verticalAlign: "-2px", marginRight: 4 }} />
                Reset
              </button>
            </div>
          </>
        )}

        {section === "apps" && (
          <>
            <div className="add-app-form">
              <input
                className="glass-input"
                placeholder="Label (e.g. YouTube)"
                value={appName}
                onFocus={() => onFocusInput(true)}
                onBlur={() => onFocusInput(false)}
                onChange={(e) => setAppName(e.target.value)}
              />
              <input
                className="glass-input"
                placeholder="Path, exe, or URL (https://youtube.com)"
                value={appTarget}
                onFocus={() => onFocusInput(true)}
                onBlur={() => onFocusInput(false)}
                onChange={(e) => setAppTarget(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") handleAddApp();
                }}
              />
              <button className="primary-pill-btn" onClick={handleAddApp}>
                <Plus size={13} style={{ verticalAlign: "-2px" }} /> Add
              </button>
            </div>

            {config.quickApps.map((app) => (
              <div key={app.id} className="setting-row">
                <div className="setting-label">
                  <strong>{app.name}</strong>
                  <span>{app.target}</span>
                </div>
                <button
                  className="danger-pill-btn"
                  onClick={() => handleRemoveApp(app.id)}
                  title="Remove shortcut"
                >
                  <Trash2 size={12} />
                </button>
              </div>
            ))}
          </>
        )}
      </div>
    </div>
  );
};
