import React, { useState } from "react";
import { Plus, RotateCcw, Sliders, Trash2, X } from "lucide-react";
import {
  AppConfig,
  DockPosition,
  GlassPreset,
  IslandTabId,
  QuickApp,
} from "../types";
import { LiquidSurface } from "./LiquidSurface";

interface SettingsDrawerProps {
  config: AppConfig;
  onUpdate: (patch: Partial<AppConfig>) => void;
  onReset: () => void;
  onClose: () => void;
  onFocusInput: (focusable: boolean) => void;
  backdropCanvasSource: HTMLCanvasElement | null;
  backdropTick: number;
  drawerRef: React.RefObject<HTMLDivElement>;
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

const ALL_TABS: { id: IslandTabId; label: string }[] = [
  { id: "media", label: "Media" },
  { id: "timer", label: "Timer" },
  { id: "apps", label: "Apps" },
  { id: "clipboard", label: "Clipboard" },
];

export const SettingsDrawer: React.FC<SettingsDrawerProps> = ({
  config,
  onUpdate,
  onReset,
  onClose,
  onFocusInput,
  backdropCanvasSource,
  backdropTick,
  drawerRef,
}) => {
  const [section, setSection] = useState<"glass" | "layout" | "modules" | "apps">("glass");
  const [appName, setAppName] = useState("");
  const [appTarget, setAppTarget] = useState("");

  const toggleTab = (tabId: IslandTabId) => {
    const exists = config.enabledTabs.includes(tabId);
    let next: IslandTabId[];
    if (exists) {
      if (config.enabledTabs.length <= 1) return; // keep at least 1 tab
      next = config.enabledTabs.filter((t) => t !== tabId);
    } else {
      next = [...config.enabledTabs, tabId];
    }
    onUpdate({ enabledTabs: next });
  };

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
    <LiquidSurface
      preset={config.glassPreset}
      liveBackdrop={config.liveBackdrop}
      refractionEnabled={config.refractionEnabled}
      className="settings-drawer"
      backdropCanvasSource={backdropCanvasSource}
      backdropTick={backdropTick}
      containerRef={drawerRef}
    >
      <div className="settings-inner">
        <div className="settings-header">
          <div className="settings-title">
            <Sliders size={14} style={{ color: "var(--accent)" }} />
            <span>Dynamic Rust Studio</span>
          </div>

          <div className="settings-nav">
            {(["glass", "layout", "modules", "apps"] as const).map((tab) => (
              <button
                key={tab}
                className={`settings-nav-btn ${section === tab ? "active" : ""}`}
                onClick={() => setSection(tab)}
              >
                {tab === "glass"
                  ? "Glass"
                  : tab === "layout"
                    ? "Layout"
                    : tab === "modules"
                      ? "Modules"
                      : "Apps"}
              </button>
            ))}
          </div>

          <button className="icon-glass-btn" onClick={onClose} title="Close Settings">
            <X size={14} />
          </button>
        </div>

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
                  <strong>Glass Blur</strong>
                  <span>Frosted backdrop intensity ({config.blurStrength}px)</span>
                </div>
                <div className="setting-control" style={{ width: 150 }}>
                  <input
                    type="range"
                    className="glass-slider"
                    min={6}
                    max={32}
                    value={config.blurStrength}
                    onChange={(e) => onUpdate({ blurStrength: Number(e.target.value) })}
                  />
                </div>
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
                    min={12}
                    max={80}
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
                  <span>iPhone liquid edge highlight ({Math.round(config.specularIntensity * 100)}%)</span>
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
                  <strong>Live Desktop Glass Backdrop</strong>
                  <span>Real-time refractive blur of windows behind pill</span>
                </div>
                <button
                  className={`toggle-switch ${config.liveBackdrop ? "on" : ""}`}
                  onClick={() => onUpdate({ liveBackdrop: !config.liveBackdrop })}
                />
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Liquid Optical Refraction</strong>
                  <span>Curved glass edge distortion shader</span>
                </div>
                <button
                  className={`toggle-switch ${config.refractionEnabled ? "on" : ""}`}
                  onClick={() => onUpdate({ refractionEnabled: !config.refractionEnabled })}
                />
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Ambient Album Glow</strong>
                  <span>Softly tint glass with current album artwork</span>
                </div>
                <button
                  className={`toggle-switch ${config.ambientGlow ? "on" : ""}`}
                  onClick={() => onUpdate({ ambientGlow: !config.ambientGlow })}
                />
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Accent Color</strong>
                  <span>Highlights, visualizer & controls</span>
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

          {section === "layout" && (
            <>
              <div className="setting-row">
                <div className="setting-label">
                  <strong>Dock Position</strong>
                  <span>Snap island to top screen edge</span>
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
                  <strong>Horizontal Offset</strong>
                  <span>Fine-tune X position ({config.horizontalOffset}px)</span>
                </div>
                <div className="setting-control" style={{ width: 150 }}>
                  <input
                    type="range"
                    className="glass-slider"
                    min={-300}
                    max={300}
                    step={5}
                    value={config.horizontalOffset}
                    onChange={(e) => onUpdate({ horizontalOffset: Number(e.target.value) })}
                  />
                </div>
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Island Scale</strong>
                  <span>Resize pill ({Math.round(config.scale * 100)}%)</span>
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
                    max={12000}
                    step={500}
                    value={config.autoCollapseMs}
                    onChange={(e) => onUpdate({ autoCollapseMs: Number(e.target.value) })}
                  />
                </div>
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

          {section === "modules" && (
            <>
              <div className="setting-row">
                <div className="setting-label">
                  <strong>Active Island Tabs</strong>
                  <span>Choose which panels appear when expanded</span>
                </div>
                <div className="settings-nav">
                  {ALL_TABS.map((t) => (
                    <button
                      key={t.id}
                      className={`settings-nav-btn ${config.enabledTabs.includes(t.id) ? "active" : ""}`}
                      onClick={() => toggleTab(t.id)}
                    >
                      {t.label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Idle Clock</strong>
                  <span>Display live time in collapsed pill</span>
                </div>
                <button
                  className={`toggle-switch ${config.showClock ? "on" : ""}`}
                  onClick={() => onUpdate({ showClock: !config.showClock })}
                />
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>24-Hour Clock Format</strong>
                  <span>Toggle 24h vs 12h AM/PM</span>
                </div>
                <button
                  className={`toggle-switch ${config.clock24h ? "on" : ""}`}
                  onClick={() => onUpdate({ clock24h: !config.clock24h })}
                />
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Mini Media in Idle Pill</strong>
                  <span>Show album art & equalizer when playing</span>
                </div>
                <button
                  className={`toggle-switch ${config.showMediaInIdle ? "on" : ""}`}
                  onClick={() => onUpdate({ showMediaInIdle: !config.showMediaInIdle })}
                />
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Battery Indicator</strong>
                  <span>Show battery % & charging icon on laptops</span>
                </div>
                <button
                  className={`toggle-switch ${config.showBattery ? "on" : ""}`}
                  onClick={() => onUpdate({ showBattery: !config.showBattery })}
                />
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>CPU & RAM Telemetry</strong>
                  <span>Show live system load inside idle pill</span>
                </div>
                <button
                  className={`toggle-switch ${config.showSysStats ? "on" : ""}`}
                  onClick={() => onUpdate({ showSysStats: !config.showSysStats })}
                />
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Volume Flyout HUD</strong>
                  <span>Pop open glass volume bar on scroll or volume keys</span>
                </div>
                <button
                  className={`toggle-switch ${config.showVolumeHud ? "on" : ""}`}
                  onClick={() => onUpdate({ showVolumeHud: !config.showVolumeHud })}
                />
              </div>
            </>
          )}

          {section === "apps" && (
            <>
              <div className="add-app-form">
                <input
                  className="glass-input"
                  placeholder="Label (e.g. VS Code)"
                  value={appName}
                  onFocus={() => onFocusInput(true)}
                  onBlur={() => onFocusInput(false)}
                  onChange={(e) => setAppName(e.target.value)}
                />
                <input
                  className="glass-input"
                  placeholder="Path, exe, or URL (e.g. code, https://...)"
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
    </LiquidSurface>
  );
};
