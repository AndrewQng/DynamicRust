import React, { useState } from "react";
import {
  ArrowLeft,
  Cpu,
  Gauge,
  MemoryStick,
  Plus,
  RotateCcw,
  Sliders,
  Trash2,
  Type,
  X,
} from "lucide-react";
import {
  AppConfig,
  DockPosition,
  FontSharpness,
  GlassPreset,
  HardwareProfile,
  MemoryMode,
  QuickApp,
} from "../types";

interface SettingsPanelProps {
  config: AppConfig;
  hardware: HardwareProfile | null;
  liveFps: number;
  onUpdate: (patch: Partial<AppConfig>) => void;
  onReset: () => void;
  onTrimMemory: () => void;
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

const FONT_PRESETS = [
  { id: "Segoe UI Variable Text", label: "Segoe Var" },
  { id: "Inter", label: "Inter" },
  { id: "SF Pro Display", label: "SF Pro" },
  { id: "Consolas", label: "Mono" },
];

interface NumericSliderProps {
  value: number;
  min: number;
  max: number;
  step?: number;
  unit?: string;
  onChange: (val: number) => void;
  onFocusInput: (focusable: boolean) => void;
  sliderWidth?: number;
}

const NumericSlider: React.FC<NumericSliderProps> = ({
  value,
  min,
  max,
  step = 1,
  unit = "",
  onChange,
  onFocusInput,
  sliderWidth = 104,
}) => {
  const clampCommit = (raw: string) => {
    const parsed = Number(raw);
    if (!Number.isFinite(parsed)) return;
    const clamped = Math.min(max, Math.max(min, parsed));
    onChange(clamped);
  };

  return (
    <div className="setting-control numeric-slider-control">
      <input
        type="range"
        className="glass-slider"
        style={{ width: sliderWidth }}
        min={min}
        max={max}
        step={step}
        value={Math.min(max, Math.max(min, value))}
        onChange={(e) => onChange(Number(e.target.value))}
      />
      <div className="num-input-wrap">
        <input
          type="number"
          className="glass-num-input"
          min={min}
          max={max}
          step={step}
          value={value}
          onFocus={() => onFocusInput(true)}
          onBlur={(e) => {
            clampCommit(e.target.value);
            onFocusInput(false);
          }}
          onChange={(e) => {
            const parsed = Number(e.target.value);
            if (Number.isFinite(parsed)) onChange(parsed);
          }}
        />
        {unit && <span className="num-unit">{unit}</span>}
      </div>
    </div>
  );
};

export const SettingsDrawer: React.FC<SettingsPanelProps> = ({
  config,
  hardware,
  liveFps,
  onUpdate,
  onReset,
  onTrimMemory,
  onBack,
  onCloseAll,
  onFocusInput,
}) => {
  const [section, setSection] = useState<"engine" | "glass" | "dock" | "island" | "apps">(
    "engine"
  );
  const [appName, setAppName] = useState("");
  const [appTarget, setAppTarget] = useState("");

  const detectedHz = hardware?.detectedRefreshHz ?? 60;
  const effectiveFps = config.targetFps > 0 ? config.targetFps : detectedHz;
  const effectiveHitHz =
    config.hitTestHz > 0
      ? config.hitTestHz
      : hardware?.effectiveHitTestHz ?? Math.min(360, detectedHz);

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
      {/* Row 1: Clean Title + Actions */}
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

      {/* Row 2: 5-Tab Section Switcher */}
      <div className="studio-nav-bar five-tabs">
        {(
          [
            { id: "engine", label: "Engine" },
            { id: "glass", label: "Glass" },
            { id: "island", label: "Island" },
            { id: "dock", label: "Dock" },
            { id: "apps", label: "Apps" },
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
        {section === "engine" && (
          <>
            {/* Hardware Auto-Detected Banner */}
            <div className="hw-telemetry-strip">
              <div className="hw-stat-chip">
                <Gauge size={12} style={{ color: "var(--accent)" }} />
                <span>
                  {detectedHz}Hz · <strong>{liveFps || effectiveFps} FPS</strong>
                </span>
              </div>
              <div className="hw-stat-chip">
                <MemoryStick size={12} style={{ color: "#34d399" }} />
                <span>
                  Host <strong>{hardware ? `${hardware.appRamMb} MB` : "..."}</strong>
                </span>
              </div>
              <div className="hw-stat-chip">
                <Cpu size={12} style={{ color: "#a78bfa" }} />
                <span>
                  {hardware ? `${hardware.cpuCores}C · ${hardware.totalRamGb}GB` : "..."}
                </span>
              </div>
              <button className="hw-trim-btn" onClick={onTrimMemory} title="Release unused RAM">
                Trim RAM
              </button>
            </div>

            {/* Refresh Rate / FPS Target */}
            <div className="setting-row">
              <div className="setting-label">
                <strong>Target Refresh Rate (Hz)</strong>
                <span>
                  {config.targetFps === 0
                    ? `Auto-matched to ${detectedHz}Hz monitor`
                    : `Custom target: ${config.targetFps}Hz (0 = Auto)`}
                </span>
              </div>
              <div className="setting-control">
                <button
                  className={`settings-nav-btn ${config.targetFps === 0 ? "active" : ""}`}
                  onClick={() => onUpdate({ targetFps: 0 })}
                >
                  Auto
                </button>
                <div className="num-input-wrap">
                  <input
                    type="number"
                    className="glass-num-input"
                    min={0}
                    max={500}
                    step={10}
                    value={config.targetFps === 0 ? detectedHz : config.targetFps}
                    onFocus={() => onFocusInput(true)}
                    onBlur={(e) => {
                      const v = Number(e.target.value);
                      if (Number.isFinite(v)) {
                        onUpdate({
                          targetFps: v <= 0 ? 0 : Math.min(500, Math.max(30, Math.round(v))),
                        });
                      }
                      onFocusInput(false);
                    }}
                    onChange={(e) => {
                      const v = Number(e.target.value);
                      if (Number.isFinite(v) && v >= 0 && v <= 500) {
                        onUpdate({ targetFps: Math.round(v) });
                      }
                    }}
                  />
                  <span className="num-unit">Hz</span>
                </div>
              </div>
            </div>

            {/* Adaptive Hit-Test Polling Rate */}
            <div className="setting-row">
              <div className="setting-label">
                <strong>Hit-Test Polling Rate</strong>
                <span>
                  {config.hitTestHz === 0
                    ? `Adaptive up to ${effectiveHitHz}Hz near overlay (0% idle CPU)`
                    : `Custom active rate: ${config.hitTestHz}Hz (0 = Auto)`}
                </span>
              </div>
              <div className="setting-control">
                <button
                  className={`settings-nav-btn ${config.hitTestHz === 0 ? "active" : ""}`}
                  onClick={() => onUpdate({ hitTestHz: 0 })}
                >
                  Auto
                </button>
                <div className="num-input-wrap">
                  <input
                    type="number"
                    className="glass-num-input"
                    min={0}
                    max={500}
                    step={10}
                    value={config.hitTestHz === 0 ? effectiveHitHz : config.hitTestHz}
                    onFocus={() => onFocusInput(true)}
                    onBlur={(e) => {
                      const v = Number(e.target.value);
                      if (Number.isFinite(v)) {
                        onUpdate({
                          hitTestHz: v <= 0 ? 0 : Math.min(500, Math.max(30, Math.round(v))),
                        });
                      }
                      onFocusInput(false);
                    }}
                    onChange={(e) => {
                      const v = Number(e.target.value);
                      if (Number.isFinite(v) && v >= 0 && v <= 500) {
                        onUpdate({ hitTestHz: Math.round(v) });
                      }
                    }}
                  />
                  <span className="num-unit">Hz</span>
                </div>
              </div>
            </div>

            {/* RAM Optimization Profile */}
            <div className="setting-row">
              <div className="setting-label">
                <strong>RAM Mode</strong>
                <span>Idle low-memory target & lazy Dock</span>
              </div>
              <div className="settings-nav">
                {(
                  [
                    { id: "ultra-low", label: "Ultra-Low" },
                    { id: "balanced", label: "Balanced" },
                    { id: "performance", label: "Perf" },
                  ] as { id: MemoryMode; label: string }[]
                ).map((m) => (
                  <button
                    key={m.id}
                    className={`settings-nav-btn ${config.memoryMode === m.id ? "active" : ""}`}
                    onClick={() => onUpdate({ memoryMode: m.id })}
                  >
                    {m.label}
                  </button>
                ))}
              </div>
            </div>

            {/* Animation Speed & Reduce Motion */}
            <div className="setting-row">
              <div className="setting-label">
                <strong>Animation Speed</strong>
                <span>Snappiness multiplier ({config.animationSpeed.toFixed(2)}x)</span>
              </div>
              <NumericSlider
                value={Number(config.animationSpeed.toFixed(2))}
                min={0.3}
                max={2.0}
                step={0.05}
                unit="x"
                onChange={(val) => onUpdate({ animationSpeed: val })}
                onFocusInput={onFocusInput}
              />
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>VSync & Motion</strong>
                <span>Uncap needs restart · Live FPS badge</span>
              </div>
              <div className="settings-nav">
                <button
                  className={`settings-nav-btn ${config.uncapFps ? "active" : ""}`}
                  onClick={() => onUpdate({ uncapFps: !config.uncapFps })}
                  title="Requires app restart to toggle WebView2 VSync flag"
                >
                  {config.uncapFps ? "Uncap ON" : "VSync"}
                </button>
                <button
                  className={`settings-nav-btn ${config.reduceMotion ? "active" : ""}`}
                  onClick={() => onUpdate({ reduceMotion: !config.reduceMotion })}
                >
                  {config.reduceMotion ? "No Anim" : "Smooth"}
                </button>
                <button
                  className={`settings-nav-btn ${config.showFpsOverlay ? "active" : ""}`}
                  onClick={() => onUpdate({ showFpsOverlay: !config.showFpsOverlay })}
                >
                  FPS
                </button>
              </div>
            </div>

            {/* Typography & Anti-Pixelation */}
            <div className="setting-section-divider">
              <Type size={12} style={{ color: "var(--accent)" }} />
              <span>Typography & Anti-Pixelation</span>
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Font Rendering</strong>
                <span>Subpixel contrast on transparent glass</span>
              </div>
              <div className="settings-nav">
                {(
                  [
                    { id: "crisp", label: "Crisp" },
                    { id: "smooth", label: "Smooth" },
                    { id: "native", label: "Native" },
                  ] as { id: FontSharpness; label: string }[]
                ).map((mode) => (
                  <button
                    key={mode.id}
                    className={`settings-nav-btn ${config.fontSharpness === mode.id ? "active" : ""}`}
                    onClick={() => onUpdate({ fontSharpness: mode.id })}
                  >
                    {mode.label}
                  </button>
                ))}
              </div>
            </div>

            <div className="setting-row vertical">
              <div className="setting-row-top">
                <div className="setting-label">
                  <strong>Font Family</strong>
                  <span>Preset or custom Windows font</span>
                </div>
                <div className="settings-nav">
                  {FONT_PRESETS.map((f) => (
                    <button
                      key={f.id}
                      className={`settings-nav-btn ${config.fontFamily === f.id ? "active" : ""}`}
                      onClick={() => onUpdate({ fontFamily: f.id })}
                    >
                      {f.label}
                    </button>
                  ))}
                </div>
              </div>
              <input
                className="glass-input compact"
                placeholder="Type any installed Windows font name..."
                value={config.fontFamily}
                onFocus={() => onFocusInput(true)}
                onBlur={() => onFocusInput(false)}
                onChange={(e) => onUpdate({ fontFamily: e.target.value })}
              />
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Font Size Scale</strong>
                <span>Crisp integer scaling ({Math.round(config.fontScale * 100)}%)</span>
              </div>
              <NumericSlider
                value={Math.round(config.fontScale * 100)}
                min={85}
                max={135}
                step={1}
                unit="%"
                onChange={(val) => onUpdate({ fontScale: val / 100 })}
                onFocusInput={onFocusInput}
              />
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Font Weight</strong>
                <span>Boost stroke weight to eliminate thin pixel jaggedness</span>
              </div>
              <NumericSlider
                value={config.fontWeight}
                min={400}
                max={700}
                step={50}
                onChange={(val) => onUpdate({ fontWeight: val })}
                onFocusInput={onFocusInput}
              />
            </div>
          </>
        )}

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
              <NumericSlider
                value={Math.round(config.glassOpacity * 100)}
                min={20}
                max={88}
                unit="%"
                onChange={(val) => onUpdate({ glassOpacity: val / 100 })}
                onFocusInput={onFocusInput}
              />
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Specular Rim & Sheen</strong>
                <span>Glass border highlight ({Math.round(config.specularIntensity * 100)}%)</span>
              </div>
              <NumericSlider
                value={Math.round(config.specularIntensity * 100)}
                min={0}
                max={100}
                unit="%"
                onChange={(val) => onUpdate({ specularIntensity: val / 100 })}
                onFocusInput={onFocusInput}
              />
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
                <span>Lazy-loaded (uses 0 MB RAM when turned off)</span>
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
                <strong>System Tray on Dock</strong>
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
              <NumericSlider
                value={config.dockIconSize}
                min={32}
                max={64}
                unit="px"
                onChange={(val) => onUpdate({ dockIconSize: val })}
                onFocusInput={onFocusInput}
              />
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Hover Magnification</strong>
                <span>Smooth wave zoom ({config.dockMagnification.toFixed(2)}x)</span>
              </div>
              <NumericSlider
                value={Number(config.dockMagnification.toFixed(2))}
                min={1.0}
                max={1.55}
                step={0.02}
                unit="x"
                onChange={(val) => onUpdate({ dockMagnification: val })}
                onFocusInput={onFocusInput}
              />
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Bottom Margin Offset</strong>
                <span>Distance from bottom edge ({config.dockBottomOffset}px)</span>
              </div>
              <NumericSlider
                value={config.dockBottomOffset}
                min={4}
                max={64}
                unit="px"
                onChange={(val) => onUpdate({ dockBottomOffset: val })}
                onFocusInput={onFocusInput}
              />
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
                <strong>Hover Open Delay</strong>
                <span>Wait time before expanding ({config.hoverOpenDelayMs}ms)</span>
              </div>
              <NumericSlider
                value={config.hoverOpenDelayMs}
                min={0}
                max={800}
                step={20}
                unit="ms"
                onChange={(val) => onUpdate({ hoverOpenDelayMs: val })}
                onFocusInput={onFocusInput}
              />
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Instant Collapse on Leave</strong>
                <span>Collapse immediately the moment cursor leaves border</span>
              </div>
              <button
                className={`toggle-switch ${config.instantCollapse ? "on" : ""}`}
                onClick={() => onUpdate({ instantCollapse: !config.instantCollapse })}
              />
            </div>

            {!config.instantCollapse && (
              <div className="setting-row">
                <div className="setting-label">
                  <strong>Auto-Collapse Delay</strong>
                  <span>
                    {config.autoCollapseMs === 0
                      ? "Manual collapse only"
                      : `${config.autoCollapseMs}ms after mouse leaves`}
                  </span>
                </div>
                <NumericSlider
                  value={config.autoCollapseMs}
                  min={0}
                  max={6000}
                  step={50}
                  unit="ms"
                  onChange={(val) => onUpdate({ autoCollapseMs: val })}
                  onFocusInput={onFocusInput}
                />
              </div>
            )}

            <div className="setting-row">
              <div className="setting-label">
                <strong>Top / Horizontal Offset</strong>
                <span>Position fine-tuning in pixels</span>
              </div>
              <div className="setting-control">
                <div className="num-input-wrap">
                  <span className="num-unit">Y</span>
                  <input
                    type="number"
                    className="glass-num-input"
                    min={0}
                    max={80}
                    value={config.topOffset}
                    onFocus={() => onFocusInput(true)}
                    onBlur={(e) => {
                      const v = Number(e.target.value);
                      if (Number.isFinite(v)) {
                        onUpdate({ topOffset: Math.min(80, Math.max(0, Math.round(v))) });
                      }
                      onFocusInput(false);
                    }}
                    onChange={(e) => {
                      const v = Number(e.target.value);
                      if (Number.isFinite(v)) onUpdate({ topOffset: Math.round(v) });
                    }}
                  />
                </div>
                <div className="num-input-wrap">
                  <span className="num-unit">X</span>
                  <input
                    type="number"
                    className="glass-num-input"
                    min={-300}
                    max={300}
                    value={config.horizontalOffset}
                    onFocus={() => onFocusInput(true)}
                    onBlur={(e) => {
                      const v = Number(e.target.value);
                      if (Number.isFinite(v)) {
                        onUpdate({
                          horizontalOffset: Math.min(300, Math.max(-300, Math.round(v))),
                        });
                      }
                      onFocusInput(false);
                    }}
                    onChange={(e) => {
                      const v = Number(e.target.value);
                      if (Number.isFinite(v)) onUpdate({ horizontalOffset: Math.round(v) });
                    }}
                  />
                </div>
              </div>
            </div>

            <div className="setting-row">
              <div className="setting-label">
                <strong>Island Scale</strong>
                <span>Native DPI-crisp zoom ({Math.round(config.scale * 100)}%)</span>
              </div>
              <NumericSlider
                value={Math.round(config.scale * 100)}
                min={85}
                max={125}
                unit="%"
                onChange={(val) => onUpdate({ scale: val / 100 })}
                onFocusInput={onFocusInput}
              />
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
                <span>Zero-alloc Win32 stats inside collapsed pill</span>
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
