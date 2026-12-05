import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Activity,
  AppWindow,
  BatteryCharging,
  BatteryFull,
  ChevronUp,
  Folder,
  Globe,
  Layers,
  Monitor,
  Rocket,
  Search,
  Terminal,
  Volume2,
  VolumeX,
  Wifi,
  WifiOff,
} from "lucide-react";
import {
  AppConfig,
  applyVisualThemeVars,
  DEFAULT_CONFIG,
  DockWindowItem,
  HitRect,
  InstalledApp,
  QuickApp,
  SystemStats,
  VolumeState,
} from "../types";
import { LiquidSurface } from "./LiquidSurface";
import {
  CalendarPopover,
  ControlCenterPopover,
  DockContextMenu,
  DockContextTarget,
  SpotlightPopover,
} from "./DockPopovers";

type ActivePopover = null | "spotlight" | "control-center" | "calendar" | "context";

function WindowsLogo({ size }: { size: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
      <rect x="2.5" y="2.5" width="8.6" height="8.6" rx="1.6" fill="#60cdff" />
      <rect x="12.9" y="2.5" width="8.6" height="8.6" rx="1.6" fill="#38bdf8" />
      <rect x="2.5" y="12.9" width="8.6" height="8.6" rx="1.6" fill="#38bdf8" />
      <rect x="12.9" y="12.9" width="8.6" height="8.6" rx="1.6" fill="#0ea5e9" />
    </svg>
  );
}

function renderPinnedIcon(icon: string, color: string, size: number) {
  const props = { size, style: { color } };
  switch (icon) {
    case "folder":
      return <Folder {...props} />;
    case "terminal":
      return <Terminal {...props} />;
    case "activity":
      return <Activity {...props} />;
    case "globe":
      return <Globe {...props} />;
    default:
      return <Rocket {...props} />;
  }
}

function formatTrayTime(date: Date, is24h: boolean): string {
  let h = date.getHours();
  const m = String(date.getMinutes()).padStart(2, "0");
  if (is24h) return `${String(h).padStart(2, "0")}:${m}`;
  const suffix = h >= 12 ? "PM" : "AM";
  h = h % 12 || 12;
  return `${h}:${m} ${suffix}`;
}

function formatTrayDate(date: Date): string {
  return `${date.getDate()}/${date.getMonth() + 1}/${date.getFullYear()}`;
}

export const DockBar: React.FC = () => {
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [runningWindows, setRunningWindows] = useState<DockWindowItem[]>([]);
  const [installedApps, setInstalledApps] = useState<InstalledApp[]>([]);
  const [volume, setVolume] = useState<VolumeState>({ level: 50, muted: false });
  const [stats, setStats] = useState<SystemStats>({
    hasBattery: false,
    batteryPercent: 100,
    isCharging: true,
    cpuPercent: 0,
    ramPercent: 0,
    ramUsedGb: 0,
    ramTotalGb: 0,
    inputLang: "ENG",
    isOnline: true,
  });
  const [now, setNow] = useState(() => new Date());
  const [hoverIdx, setHoverIdx] = useState<number | null>(null);
  const [activePopover, setActivePopover] = useState<ActivePopover>(null);
  const [contextTarget, setContextTarget] = useState<DockContextTarget | null>(null);

  const dockRef = useRef<HTMLDivElement>(null);
  const popoverRef = useRef<HTMLDivElement>(null);
  const iconCacheRef = useRef<Map<string, string>>(new Map());
  const configRef = useRef<AppConfig>(DEFAULT_CONFIG);

  const mergeWindowIcons = useCallback((items: DockWindowItem[]): DockWindowItem[] => {
    const cache = iconCacheRef.current;
    // Keep cache bounded to 48 entries in JS heap
    if (cache.size > 48) {
      cache.clear();
    }
    return items.map((item) => {
      const key = item.exePath.toLowerCase();
      if (item.icon && key) {
        cache.set(key, item.icon);
        return item;
      }
      if (!item.icon && key && cache.has(key)) {
        return { ...item, icon: cache.get(key) ?? null };
      }
      return item;
    });
  }, []);

  useEffect(() => {
    configRef.current = config;
    applyVisualThemeVars(config);
  }, [config]);

  useEffect(() => {
    const id = window.setInterval(() => setNow(new Date()), 15000);
    return () => window.clearInterval(id);
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setActivePopover(null);
        setContextTarget(null);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  useEffect(() => {
    let mounted = true;
    (async () => {
      try {
        const [cfg, wins, vol, sys] = await Promise.all([
          invoke<AppConfig>("get_config"),
          invoke<DockWindowItem[]>("get_dock_windows"),
          invoke<VolumeState>("get_volume"),
          invoke<SystemStats>("get_system_stats"),
        ]);
        if (!mounted) return;
        setConfig(cfg);
        setRunningWindows(mergeWindowIcons(wins));
        setVolume(vol);
        setStats(sys);
      } catch (err) {
        console.error("Dock init error:", err);
      }
    })();

    const unlisteners = [
      listen<AppConfig>("config-synced", (e) => setConfig(e.payload)),
      listen<DockWindowItem[]>("dock-windows-updated", (e) =>
        setRunningWindows(mergeWindowIcons(e.payload))
      ),
      listen<VolumeState>("volume-changed", (e) => setVolume(e.payload)),
      listen<SystemStats>("system-stats", (e) => setStats(e.payload)),
    ];

    return () => {
      mounted = false;
      unlisteners.forEach((p) => p.then((fn) => fn()));
    };
  }, [mergeWindowIcons]);

  // Lazy-load Spotlight apps ONLY when Spotlight opens, and free icon RAM when closed!
  useEffect(() => {
    if (activePopover === "spotlight") {
      invoke<InstalledApp[]>("get_installed_apps")
        .then(setInstalledApps)
        .catch(() => {});
    } else if (installedApps.length > 0 && configRef.current.memoryMode === "ultra-low") {
      setInstalledApps([]);
      invoke("release_installed_apps_cache").catch(() => {});
    }
  }, [activePopover, installedApps.length]);

  const syncHitRects = useCallback(() => {
    const rects: HitRect[] = [];
    if (dockRef.current) {
      const r = dockRef.current.getBoundingClientRect();
      rects.push({ x: r.left - 12, y: r.top - 30, width: r.width + 24, height: r.height + 36 });
    }
    if (activePopover && popoverRef.current) {
      const r = popoverRef.current.getBoundingClientRect();
      rects.push({ x: r.left - 6, y: r.top - 6, width: r.width + 12, height: r.height + 12 });
    }
    if (rects.length > 0) {
      invoke("update_hit_rects", { label: "dock", rects }).catch(() => {});
    }
  }, [activePopover]);

  useEffect(() => {
    syncHitRects();
    const t1 = window.setTimeout(syncHitRects, 80);
    const t2 = window.setTimeout(syncHitRects, 280);
    const ro = new ResizeObserver(syncHitRects);
    if (dockRef.current) ro.observe(dockRef.current);
    if (popoverRef.current) ro.observe(popoverRef.current);
    return () => {
      window.clearTimeout(t1);
      window.clearTimeout(t2);
      ro.disconnect();
    };
  }, [
    runningWindows.length,
    config,
    stats.hasBattery,
    hoverIdx,
    activePopover,
    contextTarget,
    syncHitRects,
  ]);

  const togglePopover = (pop: Exclude<ActivePopover, null | "context">) => {
    setContextTarget(null);
    setActivePopover((prev) => (prev === pop ? null : pop));
  };

  const persistConfigPatch = (patch: Partial<AppConfig>) => {
    setConfig((prev) => {
      const next = { ...prev, ...patch };
      invoke("save_config", { newConfig: next }).catch(console.error);
      return next;
    });
  };

  const focusRunningWin = (win: DockWindowItem) => {
    setRunningWindows((prev) =>
      prev.map((w) => {
        if (w.hwnd === win.hwnd) {
          const willMinimize = w.isActive && !w.isMinimized;
          return { ...w, isActive: !willMinimize, isMinimized: willMinimize };
        }
        return { ...w, isActive: false };
      })
    );
    invoke("focus_dock_window", { hwnd: win.hwnd }).catch(() => {});
  };

  const closeRunningWin = (win: DockWindowItem) => {
    setRunningWindows((prev) => prev.filter((w) => w.hwnd !== win.hwnd));
    invoke("close_dock_window", { hwnd: win.hwnd }).catch(() => {});
  };

  const pinRunningWin = (win: DockWindowItem) => {
    if (!win.exePath) return;
    const newApp: QuickApp = {
      id: `pin-${Date.now()}`,
      name: win.appName,
      target: win.exePath,
      icon: "rocket",
      color: config.accentColor,
    };
    persistConfigPatch({ quickApps: [...config.quickApps, newApp] });
  };

  const removePinnedApp = (id: string) => {
    persistConfigPatch({ quickApps: config.quickApps.filter((a) => a.id !== id) });
  };

  const pinnedApps: QuickApp[] = config.quickApps;
  const visibleRunning = useMemo(() => {
    if (!config.dockShowRunningApps) return [];
    return runningWindows;
  }, [config.dockShowRunningApps, runningWindows]);

  // Responsive uniform icon sizing: shrinks cleanly if many apps are open so icons NEVER clip!
  const totalIcons = 3 + pinnedApps.length + visibleRunning.length;
  const iconSize = useMemo(() => {
    const base = config.dockIconSize;
    if (totalIcons <= 12) return base;
    if (totalIcons <= 16) return Math.max(36, base - 4);
    return Math.max(34, base - 8);
  }, [config.dockIconSize, totalIcons]);

  const getTileStyle = (index: number): React.CSSProperties => {
    if (hoverIdx === null || config.dockMagnification <= 1.01) {
      return { width: iconSize, height: iconSize, transform: "translateY(0px)" };
    }
    const dist = Math.abs(index - hoverIdx);
    const maxMag = Math.min(config.dockMagnification, 1.44);
    if (dist === 0) {
      const sz = Math.round(iconSize * maxMag);
      return { width: sz, height: sz, transform: "translateY(-6px)" };
    }
    if (dist === 1) {
      const sz = Math.round(iconSize * (1 + (maxMag - 1) * 0.42));
      return { width: sz, height: sz, transform: "translateY(-3px)" };
    }
    if (dist === 2) {
      const sz = Math.round(iconSize * (1 + (maxMag - 1) * 0.14));
      return { width: sz, height: sz, transform: "translateY(-1px)" };
    }
    return { width: iconSize, height: iconSize, transform: "translateY(0px)" };
  };

  const handleWheelVolume: React.WheelEventHandler<HTMLDivElement> = (e) => {
    e.preventDefault();
    const delta = e.deltaY < 0 ? 4 : -4;
    invoke<VolumeState>("adjust_volume", { delta })
      .then(setVolume)
      .catch(() => {});
  };

  const systemBtnCount = 3;
  const pinnedStartIdx = systemBtnCount;
  const runningStartIdx = systemBtnCount + pinnedApps.length;

  return (
    <div className="dock-stage">
      {/* BIG RESPONSIVE UNIFIED LIQUID GLASS POPOVERS */}
      {activePopover === "spotlight" && (
        <SpotlightPopover
          config={config}
          apps={installedApps}
          popoverRef={popoverRef}
          onClose={() => setActivePopover(null)}
        />
      )}

      {activePopover === "control-center" && (
        <ControlCenterPopover
          config={config}
          stats={stats}
          volume={volume}
          onVolumeChange={setVolume}
          onToggleWinTaskbar={() =>
            persistConfigPatch({ autoHideWinTaskbar: !config.autoHideWinTaskbar })
          }
          popoverRef={popoverRef}
          onClose={() => setActivePopover(null)}
        />
      )}

      {activePopover === "calendar" && (
        <CalendarPopover
          config={config}
          popoverRef={popoverRef}
          onClose={() => setActivePopover(null)}
        />
      )}

      {activePopover === "context" && contextTarget && (
        <DockContextMenu
          config={config}
          target={contextTarget}
          isPinned={
            contextTarget.kind === "running"
              ? config.quickApps.some(
                  (a) =>
                    a.target.toLowerCase() === contextTarget.win.exePath.toLowerCase()
                )
              : true
          }
          popoverRef={popoverRef}
          onFocusRunning={focusRunningWin}
          onCloseRunning={closeRunningWin}
          onPinRunning={pinRunningWin}
          onLaunchPinned={(app) => invoke("launch_app", { target: app.target }).catch(() => {})}
          onRemovePinned={removePinnedApp}
          onClose={() => {
            setActivePopover(null);
            setContextTarget(null);
          }}
        />
      )}

      {/* UNIFORM EVENLY-ALIGNED MACOS LIQUID GLASS TASKBAR */}
      <div className="mac-dock-wrap" onMouseLeave={() => setHoverIdx(null)}>
        <LiquidSurface
          preset={config.glassPreset}
          className="mac-dock-capsule"
          containerRef={dockRef}
        >
          {/* START / SPOTLIGHT / TASK VIEW */}
          <div className="dock-item-slot" onMouseEnter={() => setHoverIdx(0)}>
            <div className="dock-tooltip">Start & Apps</div>
            <button
              className="dock-icon-btn win-start"
              style={getTileStyle(0)}
              onClick={() => togglePopover("spotlight")}
              onContextMenu={(e) => {
                e.preventDefault();
                invoke("shell_action", { action: "start" }).catch(() => {});
              }}
            >
              <WindowsLogo size={Math.round(iconSize * 0.48)} />
            </button>
            <span className={`dock-dot ${activePopover === "spotlight" ? "active" : ""}`} />
          </div>

          <div className="dock-item-slot" onMouseEnter={() => setHoverIdx(1)}>
            <div className="dock-tooltip">Search Apps</div>
            <button
              className="dock-icon-btn"
              style={getTileStyle(1)}
              onClick={() => togglePopover("spotlight")}
            >
              <Search size={Math.round(iconSize * 0.46)} style={{ color: "#e2e8f0" }} />
            </button>
            <span className="dock-dot" />
          </div>

          <div className="dock-item-slot" onMouseEnter={() => setHoverIdx(2)}>
            <div className="dock-tooltip">Task View</div>
            <button
              className="dock-icon-btn"
              style={getTileStyle(2)}
              onClick={() => {
                setActivePopover(null);
                invoke("shell_action", { action: "taskview" }).catch(() => {});
              }}
            >
              <Layers size={Math.round(iconSize * 0.46)} style={{ color: "#cbd5e1" }} />
            </button>
            <span className="dock-dot" />
          </div>

          {pinnedApps.length > 0 && <div className="dock-separator" />}

          {/* PINNED QUICK APPS */}
          {pinnedApps.map((app, i) => {
            const idx = pinnedStartIdx + i;
            return (
              <div
                key={app.id}
                className="dock-item-slot"
                onMouseEnter={() => setHoverIdx(idx)}
              >
                <div className="dock-tooltip">{app.name}</div>
                <button
                  className="dock-icon-btn"
                  style={getTileStyle(idx)}
                  onClick={() => {
                    setActivePopover(null);
                    invoke("launch_app", { target: app.target }).catch(() => {});
                  }}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    setContextTarget({ kind: "pinned", app, x: e.clientX });
                    setActivePopover("context");
                  }}
                >
                  {renderPinnedIcon(app.icon, app.color, Math.round(iconSize * 0.46))}
                </button>
                <span className="dock-dot" />
              </div>
            );
          })}

          {/* LIVE RUNNING WINDOWS APPS (UNIFORM EVEN SIZE, HD 128px ICONS) */}
          {visibleRunning.length > 0 && (
            <>
              <div className="dock-separator" />
              {visibleRunning.map((win, j) => {
                const idx = runningStartIdx + j;
                const dotClass = win.isActive
                  ? "active"
                  : win.isMinimized
                    ? "minimized"
                    : "running";
                return (
                  <div
                    key={win.hwnd}
                    className="dock-item-slot"
                    onMouseEnter={() => setHoverIdx(idx)}
                  >
                    <div className="dock-tooltip">{win.title || win.appName}</div>
                    <button
                      className="dock-icon-btn"
                      style={getTileStyle(idx)}
                      onClick={() => {
                        setActivePopover(null);
                        focusRunningWin(win);
                      }}
                      onContextMenu={(e) => {
                        e.preventDefault();
                        setContextTarget({ kind: "running", win, x: e.clientX });
                        setActivePopover("context");
                      }}
                    >
                      {win.icon ? (
                        <img src={win.icon} alt="" className="dock-icon-img" />
                      ) : (
                        <AppWindow size={Math.round(iconSize * 0.46)} />
                      )}
                    </button>
                    <span className={`dock-dot ${dotClass}`} />
                  </div>
                );
              })}
            </>
          )}

          {/* RIGHT SYSTEM TRAY (NO MEDIA PAUSE, NO EXTRA SETTINGS GEAR — EVENLY ALIGNED!) */}
          {config.dockShowDynamicPill && (
            <>
              <div className="dock-separator" />
              <div
                className="dock-tray-zone"
                style={{ height: iconSize }}
                onWheel={handleWheelVolume}
              >
                <button
                  className="tray-pill-btn"
                  onClick={() => {
                    setActivePopover(null);
                    invoke("shell_action", { action: "tray_overflow" }).catch(() => {});
                  }}
                >
                  <ChevronUp size={14} />
                </button>

                <button
                  className="tray-pill-btn"
                  onClick={() =>
                    invoke("shell_action", { action: "switch_lang" }).catch(() => {})
                  }
                >
                  {stats.inputLang || "ENG"}
                </button>

                <button
                  className={`tray-cluster-btn ${activePopover === "control-center" ? "active" : ""}`}
                  onClick={() => togglePopover("control-center")}
                >
                  {stats.isOnline ? <Wifi size={13} /> : <WifiOff size={13} />}
                  {volume.muted || volume.level === 0 ? (
                    <VolumeX size={13} />
                  ) : (
                    <Volume2 size={13} />
                  )}
                  {stats.hasBattery && (
                    <span className={`tray-battery ${stats.isCharging ? "charging" : ""}`}>
                      {stats.isCharging ? (
                        <BatteryCharging size={14} />
                      ) : (
                        <BatteryFull size={14} />
                      )}
                      {stats.batteryPercent}%
                    </span>
                  )}
                </button>

                <button
                  className={`tray-clock-btn ${activePopover === "calendar" ? "active" : ""}`}
                  onClick={() => togglePopover("calendar")}
                >
                  <span className="tray-clock-time">
                    {formatTrayTime(now, config.clock24h)}
                  </span>
                  <span className="tray-clock-date">{formatTrayDate(now)}</span>
                </button>

                <button
                  className="tray-pill-btn"
                  onClick={() => {
                    setActivePopover(null);
                    invoke("toggle_show_desktop").catch(() => {});
                  }}
                >
                  <Monitor size={14} />
                </button>
              </div>
            </>
          )}
        </LiquidSurface>
      </div>
    </div>
  );
};
