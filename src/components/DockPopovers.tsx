import React, { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Activity,
  BatteryCharging,
  BatteryFull,
  Bell,
  Bluetooth,
  ChevronLeft,
  ChevronRight,
  Cpu,
  Eye,
  EyeOff,
  Lock,
  Monitor,
  Moon,
  Pin,
  PinOff,
  Power,
  RotateCw,
  Search,
  Settings,
  Sun,
  Volume2,
  VolumeX,
  Wifi,
  WifiOff,
  X,
} from "lucide-react";
import {
  AppConfig,
  DockWindowItem,
  InstalledApp,
  QuickApp,
  SystemStats,
  VolumeState,
} from "../types";
import { LiquidSurface } from "./LiquidSurface";

/* ========================================================
   1. LIQUID GLASS SPOTLIGHT / START LAUNCHER
   ======================================================== */
interface SpotlightPopoverProps {
  config: AppConfig;
  apps: InstalledApp[];
  popoverRef: React.RefObject<HTMLDivElement>;
  onClose: () => void;
}

export const SpotlightPopover: React.FC<SpotlightPopoverProps> = ({
  config,
  apps,
  popoverRef,
  onClose,
}) => {
  const [query, setQuery] = useState("");
  const [confirmPower, setConfirmPower] = useState<"restart" | "shutdown" | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    invoke("set_focusable", { label: "dock", focusable: true }).catch(() => {});
    const t = window.setTimeout(() => inputRef.current?.focus(), 40);
    return () => {
      window.clearTimeout(t);
      invoke("set_focusable", { label: "dock", focusable: false }).catch(() => {});
    };
  }, []);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return apps.slice(0, 36);
    return apps
      .filter(
        (a) =>
          a.name.toLowerCase().includes(q) || a.category.toLowerCase().includes(q)
      )
      .slice(0, 36);
  }, [apps, query]);

  const launchAndClose = (target: string) => {
    invoke("launch_app", { target }).catch(() => {});
    onClose();
  };

  return (
    <LiquidSurface
      preset={config.glassPreset}
      className="dock-popover spotlight-popover"
      containerRef={popoverRef}
    >
      <div className="popover-inner">
        <div className="spotlight-search-bar">
          <Search size={15} style={{ color: "var(--accent)", flexShrink: 0 }} />
          <input
            ref={inputRef}
            className="spotlight-input"
            placeholder="Search apps, settings, tools..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                onClose();
              } else if (e.key === "Enter" && filtered.length > 0) {
                launchAndClose(filtered[0].target);
              }
            }}
          />
          <button className="icon-glass-btn" style={{ width: 24, height: 24 }} onClick={onClose}>
            <X size={13} />
          </button>
        </div>

        <div className="spotlight-grid">
          {filtered.length === 0 ? (
            <div className="empty-hint" style={{ gridColumn: "1 / -1" }}>
              No matching apps found
            </div>
          ) : (
            filtered.map((app) => (
              <button
                key={`${app.name}-${app.target}`}
                className="spotlight-app-card"
                onClick={() => launchAndClose(app.target)}
              >
                {app.icon ? (
                  <img src={app.icon} alt="" className="spotlight-app-icon" />
                ) : (
                  <span className="spotlight-app-badge">
                    {app.name.slice(0, 1).toUpperCase()}
                  </span>
                )}
                <div className="spotlight-app-meta">
                  <strong>{app.name}</strong>
                  <span>{app.category}</span>
                </div>
              </button>
            ))
          )}
        </div>

        <div className="spotlight-footer">
          <div className="power-row">
            <button
              className="power-chip"
              onClick={() => {
                invoke("open_studio").catch(() => {});
                onClose();
              }}
            >
              <Settings size={12} /> Studio
            </button>
            <button
              className="power-chip"
              onClick={() => launchAndClose("ms-settings:")}
            >
              <Monitor size={12} /> Win Settings
            </button>
          </div>

          <div className="power-row">
            <button
              className="power-chip"
              onClick={() => {
                invoke("power_action", { action: "lock" }).catch(() => {});
                onClose();
              }}
            >
              <Lock size={12} /> Lock
            </button>
            <button
              className="power-chip"
              onClick={() => {
                invoke("power_action", { action: "sleep" }).catch(() => {});
                onClose();
              }}
            >
              <Moon size={12} /> Sleep
            </button>
            <button
              className={`power-chip ${confirmPower === "restart" ? "danger" : ""}`}
              onClick={() => {
                if (confirmPower === "restart") {
                  invoke("power_action", { action: "restart" }).catch(() => {});
                  onClose();
                } else {
                  setConfirmPower("restart");
                }
              }}
            >
              <RotateCw size={12} /> {confirmPower === "restart" ? "Confirm?" : "Restart"}
            </button>
            <button
              className={`power-chip ${confirmPower === "shutdown" ? "danger" : ""}`}
              onClick={() => {
                if (confirmPower === "shutdown") {
                  invoke("power_action", { action: "shutdown" }).catch(() => {});
                  onClose();
                } else {
                  setConfirmPower("shutdown");
                }
              }}
            >
              <Power size={12} /> {confirmPower === "shutdown" ? "Confirm?" : "Shut Down"}
            </button>
          </div>
        </div>
      </div>
    </LiquidSurface>
  );
};

/* ========================================================
   2. LIQUID GLASS CONTROL CENTER (WIFI / VOL / BRIGHTNESS)
   ======================================================== */
interface ControlCenterPopoverProps {
  config: AppConfig;
  stats: SystemStats;
  volume: VolumeState;
  onVolumeChange: (v: VolumeState) => void;
  onToggleWinTaskbar: () => void;
  popoverRef: React.RefObject<HTMLDivElement>;
  onClose: () => void;
}

export const ControlCenterPopover: React.FC<ControlCenterPopoverProps> = ({
  config,
  stats,
  volume,
  onVolumeChange,
  onToggleWinTaskbar,
  popoverRef,
  onClose,
}) => {
  const [brightness, setBrightness] = useState<number | null>(null);

  useEffect(() => {
    invoke<number | null>("get_brightness")
      .then((val) => {
        if (typeof val === "number") setBrightness(val);
      })
      .catch(() => {});
  }, []);

  return (
    <LiquidSurface
      preset={config.glassPreset}
      className="dock-popover cc-popover"
      containerRef={popoverRef}
    >
      <div className="popover-inner">
        <div className="popover-title-row">
          <span>Control Center</span>
          <button className="icon-glass-btn" style={{ width: 24, height: 24 }} onClick={onClose}>
            <X size={13} />
          </button>
        </div>

        <div className="cc-tiles-grid">
          <button
            className={`cc-tile ${stats.isOnline ? "active" : ""}`}
            onClick={() => {
              invoke("launch_app", { target: "ms-settings:network-wifi" }).catch(() => {});
              onClose();
            }}
          >
            {stats.isOnline ? <Wifi size={16} /> : <WifiOff size={16} />}
            <div className="cc-tile-text">
              <strong>Network</strong>
              <span>{stats.isOnline ? "Connected" : "Offline"}</span>
            </div>
          </button>

          <button
            className="cc-tile"
            onClick={() => {
              invoke("launch_app", { target: "ms-settings:bluetooth" }).catch(() => {});
              onClose();
            }}
          >
            <Bluetooth size={16} />
            <div className="cc-tile-text">
              <strong>Bluetooth</strong>
              <span>Devices</span>
            </div>
          </button>

          <button
            className="cc-tile"
            onClick={() => {
              invoke("launch_app", { target: "ms-settings:display" }).catch(() => {});
              onClose();
            }}
          >
            <Monitor size={16} />
            <div className="cc-tile-text">
              <strong>Display</strong>
              <span>Settings</span>
            </div>
          </button>

          <button
            className={`cc-tile ${config.autoHideWinTaskbar ? "active" : ""}`}
            onClick={onToggleWinTaskbar}
          >
            {config.autoHideWinTaskbar ? <EyeOff size={16} /> : <Eye size={16} />}
            <div className="cc-tile-text">
              <strong>Win Taskbar</strong>
              <span>{config.autoHideWinTaskbar ? "Hidden" : "Visible"}</span>
            </div>
          </button>
        </div>

        {/* Volume Slider Card */}
        <div className="cc-slider-card">
          <div className="cc-slider-head">
            <span>Sound</span>
            <strong>{volume.muted ? "Muted" : `${volume.level}%`}</strong>
          </div>
          <div className="cc-slider-row">
            <button
              className="hud-icon-btn"
              style={{ width: 26, height: 26 }}
              onClick={() =>
                invoke<VolumeState>("toggle_mute").then(onVolumeChange).catch(() => {})
              }
            >
              {volume.muted || volume.level === 0 ? (
                <VolumeX size={13} />
              ) : (
                <Volume2 size={13} />
              )}
            </button>
            <input
              type="range"
              className="glass-slider"
              min={0}
              max={100}
              value={volume.muted ? 0 : volume.level}
              onChange={(e) => {
                const val = Number(e.target.value);
                onVolumeChange({ level: val, muted: val === 0 });
                invoke<VolumeState>("set_volume", { level: val }).catch(() => {});
              }}
            />
          </div>
        </div>

        {/* Brightness Slider Card (shows when laptop backlight is detected) */}
        {brightness !== null && (
          <div className="cc-slider-card">
            <div className="cc-slider-head">
              <span>Brightness</span>
              <strong>{brightness}%</strong>
            </div>
            <div className="cc-slider-row">
              <div className="hud-icon-btn" style={{ width: 26, height: 26, cursor: "default" }}>
                <Sun size={13} />
              </div>
              <input
                type="range"
                className="glass-slider"
                min={5}
                max={100}
                value={brightness}
                onChange={(e) => setBrightness(Number(e.target.value))}
                onMouseUp={(e) => {
                  const val = Number((e.target as HTMLInputElement).value);
                  invoke("set_brightness", { level: val }).catch(() => {});
                }}
              />
            </div>
          </div>
        )}

        {/* System Telemetry Footer */}
        <div className="cc-telemetry-bar">
          {stats.hasBattery && (
            <span className={stats.isCharging ? "charging-txt" : ""}>
              {stats.isCharging ? <BatteryCharging size={13} /> : <BatteryFull size={13} />}
              {stats.batteryPercent}%
            </span>
          )}
          <span>
            <Cpu size={12} /> CPU {stats.cpuPercent}%
          </span>
          <span>
            <Activity size={12} /> RAM {stats.ramUsedGb}/{stats.ramTotalGb} GB
          </span>
        </div>
      </div>
    </LiquidSurface>
  );
};

/* ========================================================
   3. LIQUID GLASS CALENDAR & CLOCK POPOVER
   ======================================================== */
interface CalendarPopoverProps {
  config: AppConfig;
  popoverRef: React.RefObject<HTMLDivElement>;
  onClose: () => void;
}

const WEEKDAYS = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
const MONTHS = [
  "January",
  "February",
  "March",
  "April",
  "May",
  "June",
  "July",
  "August",
  "September",
  "October",
  "November",
  "December",
];

export const CalendarPopover: React.FC<CalendarPopoverProps> = ({
  config,
  popoverRef,
  onClose,
}) => {
  const [now, setNow] = useState(() => new Date());
  const [viewYear, setViewYear] = useState(() => new Date().getFullYear());
  const [viewMonth, setViewMonth] = useState(() => new Date().getMonth());

  useEffect(() => {
    const id = window.setInterval(() => setNow(new Date()), 1000);
    return () => window.clearInterval(id);
  }, []);

  const days = useMemo(() => {
    const first = new Date(viewYear, viewMonth, 1);
    const startOffset = (first.getDay() + 6) % 7; // Monday = 0
    const daysInMonth = new Date(viewYear, viewMonth + 1, 0).getDate();
    const cells: (number | null)[] = [];
    for (let i = 0; i < startOffset; i++) cells.push(null);
    for (let d = 1; d <= daysInMonth; d++) cells.push(d);
    return cells;
  }, [viewYear, viewMonth]);

  const isToday = (d: number | null) =>
    d !== null &&
    d === now.getDate() &&
    viewMonth === now.getMonth() &&
    viewYear === now.getFullYear();

  const shiftMonth = (delta: number) => {
    const next = new Date(viewYear, viewMonth + delta, 1);
    setViewYear(next.getFullYear());
    setViewMonth(next.getMonth());
  };

  const hh = config.clock24h
    ? String(now.getHours()).padStart(2, "0")
    : String(now.getHours() % 12 || 12);
  const mm = String(now.getMinutes()).padStart(2, "0");
  const ss = String(now.getSeconds()).padStart(2, "0");
  const ampm = config.clock24h ? "" : now.getHours() >= 12 ? " PM" : " AM";

  return (
    <LiquidSurface
      preset={config.glassPreset}
      className="dock-popover cal-popover"
      containerRef={popoverRef}
    >
      <div className="popover-inner">
        <div className="cal-clock-hero">
          <div>
            <div className="cal-big-time">
              {hh}:{mm}
              <span className="cal-secs">:{ss}{ampm}</span>
            </div>
            <div className="cal-full-date">
              {now.toLocaleDateString("en-US", {
                weekday: "long",
                month: "long",
                day: "numeric",
                year: "numeric",
              })}
            </div>
          </div>
          <button className="icon-glass-btn" style={{ width: 24, height: 24 }} onClick={onClose}>
            <X size={13} />
          </button>
        </div>

        <div className="cal-nav-row">
          <strong>
            {MONTHS[viewMonth]} {viewYear}
          </strong>
          <div style={{ display: "flex", gap: 4 }}>
            <button
              className="power-chip"
              onClick={() => {
                setViewYear(now.getFullYear());
                setViewMonth(now.getMonth());
              }}
            >
              Today
            </button>
            <button className="icon-glass-btn" style={{ width: 24, height: 24 }} onClick={() => shiftMonth(-1)}>
              <ChevronLeft size={13} />
            </button>
            <button className="icon-glass-btn" style={{ width: 24, height: 24 }} onClick={() => shiftMonth(1)}>
              <ChevronRight size={13} />
            </button>
          </div>
        </div>

        <div className="cal-grid">
          {WEEKDAYS.map((w) => (
            <div key={w} className="cal-weekday">
              {w}
            </div>
          ))}
          {days.map((d, idx) => (
            <div
              key={idx}
              className={`cal-day ${d === null ? "empty" : ""} ${isToday(d) ? "today" : ""}`}
            >
              {d ?? ""}
            </div>
          ))}
        </div>

        <div className="cal-footer">
          <button
            className="power-chip"
            style={{ width: "100%", justifyContent: "center" }}
            onClick={() => {
              invoke("shell_action", { action: "notifications" }).catch(() => {});
              onClose();
            }}
          >
            <Bell size={12} /> Windows Notifications
          </button>
        </div>
      </div>
    </LiquidSurface>
  );
};

/* ========================================================
   4. LIQUID GLASS RIGHT-CLICK CONTEXT MENU FOR DOCK ICONS
   ======================================================== */
export type DockContextTarget =
  | { kind: "running"; win: DockWindowItem; x: number }
  | { kind: "pinned"; app: QuickApp; x: number };

interface DockContextMenuProps {
  config: AppConfig;
  target: DockContextTarget;
  isPinned: boolean;
  popoverRef: React.RefObject<HTMLDivElement>;
  onFocusRunning: (win: DockWindowItem) => void;
  onCloseRunning: (win: DockWindowItem) => void;
  onPinRunning: (win: DockWindowItem) => void;
  onLaunchPinned: (app: QuickApp) => void;
  onRemovePinned: (id: string) => void;
  onClose: () => void;
}

export const DockContextMenu: React.FC<DockContextMenuProps> = ({
  config,
  target,
  isPinned,
  popoverRef,
  onFocusRunning,
  onCloseRunning,
  onPinRunning,
  onLaunchPinned,
  onRemovePinned,
  onClose,
}) => {
  const clampedLeft = Math.max(24, Math.min(target.x - 95, window.innerWidth - 220));

  return (
    <LiquidSurface
      preset={config.glassPreset}
      className="dock-popover ctx-popover"
      style={{ left: clampedLeft }}
      containerRef={popoverRef}
    >
      <div className="ctx-inner">
        <div className="ctx-header">
          {target.kind === "running" ? target.win.appName : target.app.name}
        </div>

        {target.kind === "running" ? (
          <>
            <button
              className="ctx-item"
              onClick={() => {
                onFocusRunning(target.win);
                onClose();
              }}
            >
              <Monitor size={13} />
              <span>{target.win.isActive && !target.win.isMinimized ? "Minimize" : "Show Window"}</span>
            </button>

            {target.win.exePath && !isPinned && (
              <button
                className="ctx-item"
                onClick={() => {
                  onPinRunning(target.win);
                  onClose();
                }}
              >
                <Pin size={13} />
                <span>Pin to Dock</span>
              </button>
            )}

            <button
              className="ctx-item danger"
              onClick={() => {
                onCloseRunning(target.win);
                onClose();
              }}
            >
              <X size={13} />
              <span>Close Window</span>
            </button>
          </>
        ) : (
          <>
            <button
              className="ctx-item"
              onClick={() => {
                onLaunchPinned(target.app);
                onClose();
              }}
            >
              <Monitor size={13} />
              <span>Open</span>
            </button>
            <button
              className="ctx-item danger"
              onClick={() => {
                onRemovePinned(target.app.id);
                onClose();
              }}
            >
              <PinOff size={13} />
              <span>Unpin from Dock</span>
            </button>
          </>
        )}
      </div>
    </LiquidSurface>
  );
};
