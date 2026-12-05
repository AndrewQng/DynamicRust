import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Activity,
  BatteryCharging,
  BatteryFull,
  Calculator,
  Check,
  ChevronDown,
  ClipboardList,
  Cpu,
  Folder,
  Globe,
  Grid,
  Music,
  Pause,
  Play,
  Rocket,
  RotateCcw,
  Settings,
  SkipBack,
  SkipForward,
  Sliders,
  Terminal,
  Timer,
  Trash2,
  Volume2,
  VolumeX,
  Zap,
} from "lucide-react";
import {
  AppConfig,
  ClipboardItem,
  DEFAULT_CONFIG,
  HitRect,
  IslandTabId,
  MediaInfo,
  PowerEvent,
  SystemStats,
  VolumeState,
} from "./types";
import { BACKDROP_H, BACKDROP_W, LiquidSurface } from "./components/LiquidSurface";
import { SettingsDrawer } from "./components/SettingsDrawer";

function formatClock(date: Date, is24h: boolean): string {
  let hours = date.getHours();
  const mins = String(date.getMinutes()).padStart(2, "0");
  if (is24h) {
    return `${String(hours).padStart(2, "0")}:${mins}`;
  }
  const suffix = hours >= 12 ? "PM" : "AM";
  hours = hours % 12 || 12;
  return `${hours}:${mins} ${suffix}`;
}

function formatDuration(secs: number): string {
  if (!Number.isFinite(secs) || secs < 0) return "0:00";
  const total = Math.floor(secs);
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}:${String(s).padStart(2, "0")}`;
}

function renderAppIcon(icon: string, color: string) {
  const props = { size: 17, style: { color } };
  switch (icon) {
    case "folder":
      return <Folder {...props} />;
    case "terminal":
      return <Terminal {...props} />;
    case "activity":
      return <Activity {...props} />;
    case "calculator":
      return <Calculator {...props} />;
    case "sliders":
      return <Sliders {...props} />;
    case "globe":
      return <Globe {...props} />;
    default:
      return <Rocket {...props} />;
  }
}

export function App() {
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [expanded, setExpanded] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [activeTab, setActiveTab] = useState<IslandTabId>("media");

  const [now, setNow] = useState(() => new Date());
  const [media, setMedia] = useState<MediaInfo>({
    hasSession: false,
    isPlaying: false,
    title: "",
    artist: "",
    album: "",
    appName: "",
    positionSecs: 0,
    durationSecs: 0,
    thumbnail: null,
    sessionIndex: 0,
    sessionCount: 0,
  });
  const [displayPosition, setDisplayPosition] = useState(0);
  const [isSeeking, setIsSeeking] = useState(false);

  const [volume, setVolume] = useState<VolumeState>({ level: 50, muted: false });
  const [volumeHudActive, setVolumeHudActive] = useState(false);
  const [powerToast, setPowerToast] = useState<PowerEvent | null>(null);

  const [stats, setStats] = useState<SystemStats>({
    hasBattery: false,
    batteryPercent: 100,
    isCharging: true,
    cpuPercent: 0,
    ramPercent: 0,
    ramUsedGb: 0,
    ramTotalGb: 0,
  });

  // Timer & Stopwatch state
  const [timerMode, setTimerMode] = useState<"timer" | "stopwatch">("timer");
  const [timerSeconds, setTimerSeconds] = useState(300);
  const [timerRunning, setTimerRunning] = useState(false);
  const [stopwatchSeconds, setStopwatchSeconds] = useState(0);
  const [stopwatchRunning, setStopwatchRunning] = useState(false);

  // Clipboard state
  const [clipboardItems, setClipboardItems] = useState<ClipboardItem[]>([]);
  const [clipQuery, setClipQuery] = useState("");
  const [copiedId, setCopiedId] = useState<string | null>(null);

  // Hover & timers
  const hoveredRef = useRef(false);
  const collapseTimerRef = useRef<number | null>(null);
  const volumeHudTimerRef = useRef<number | null>(null);
  const powerToastTimerRef = useRef<number | null>(null);
  const saveDebounceRef = useRef<number | null>(null);

  // DOM refs for exact click-through hit-testing
  const islandRef = useRef<HTMLDivElement>(null);
  const drawerRef = useRef<HTMLDivElement>(null);

  // Offscreen shared canvas for real-time Windows desktop backdrop capture
  const offscreenCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const [backdropTick, setBackdropTick] = useState(0);

  if (!offscreenCanvasRef.current && typeof document !== "undefined") {
    const c = document.createElement("canvas");
    c.width = BACKDROP_W;
    c.height = BACKDROP_H;
    offscreenCanvasRef.current = c;
  }

  // Apply CSS custom properties whenever config changes
  useEffect(() => {
    const root = document.documentElement;
    root.style.setProperty("--accent", config.accentColor);
    root.style.setProperty("--glass-blur", `${config.blurStrength}px`);
    root.style.setProperty("--glass-alpha", String(config.glassOpacity));
    root.style.setProperty("--specular", String(config.specularIntensity));
  }, [config]);

  // Keep activeTab valid if user disables a tab in Settings
  useEffect(() => {
    if (config.enabledTabs.length > 0 && !config.enabledTabs.includes(activeTab)) {
      setActiveTab(config.enabledTabs[0]);
    }
  }, [config.enabledTabs, activeTab]);

  // Clock tick
  useEffect(() => {
    const id = window.setInterval(() => setNow(new Date()), 1000);
    return () => window.clearInterval(id);
  }, []);

  // Media timeline smooth interpolation while playing
  useEffect(() => {
    if (!isSeeking) {
      setDisplayPosition(media.positionSecs);
    }
  }, [media.positionSecs, isSeeking]);

  useEffect(() => {
    if (!media.isPlaying || isSeeking) return;
    const id = window.setInterval(() => {
      setDisplayPosition((prev) =>
        media.durationSecs > 0 ? Math.min(prev + 0.5, media.durationSecs) : prev + 0.5
      );
    }, 500);
    return () => window.clearInterval(id);
  }, [media.isPlaying, media.durationSecs, isSeeking]);

  // Timer / Stopwatch ticker
  useEffect(() => {
    if (!timerRunning && !stopwatchRunning) return;
    const id = window.setInterval(() => {
      if (timerRunning) {
        setTimerSeconds((prev) => {
          if (prev <= 1) {
            setTimerRunning(false);
            return 0;
          }
          return prev - 1;
        });
      }
      if (stopwatchRunning) {
        setStopwatchSeconds((prev) => prev + 1);
      }
    }, 1000);
    return () => window.clearInterval(id);
  }, [timerRunning, stopwatchRunning]);

  const flashVolumeHud = useCallback(() => {
    if (!config.showVolumeHud) return;
    setVolumeHudActive(true);
    if (volumeHudTimerRef.current) window.clearTimeout(volumeHudTimerRef.current);
    volumeHudTimerRef.current = window.setTimeout(() => {
      setVolumeHudActive(false);
    }, 1900);
  }, [config.showVolumeHud]);

  // Initial load + Tauri backend event listeners
  useEffect(() => {
    let mounted = true;

    (async () => {
      try {
        const [cfg, med, vol, sys, clips] = await Promise.all([
          invoke<AppConfig>("get_config"),
          invoke<MediaInfo>("get_media"),
          invoke<VolumeState>("get_volume"),
          invoke<SystemStats>("get_system_stats"),
          invoke<ClipboardItem[]>("get_clipboard_history"),
        ]);
        if (!mounted) return;
        setConfig(cfg);
        setMedia(med);
        setVolume(vol);
        setStats(sys);
        setClipboardItems(clips);
      } catch (err) {
        console.error("Init error:", err);
      }
    })();

    const unlisteners: Promise<() => void>[] = [
      listen<MediaInfo>("media-updated", (e) => setMedia(e.payload)),
      listen<VolumeState>("volume-changed", (e) => {
        setVolume(e.payload);
        flashVolumeHud();
      }),
      listen<SystemStats>("system-stats", (e) => setStats(e.payload)),
      listen<PowerEvent>("power-changed", (e) => {
        setPowerToast(e.payload);
        if (powerToastTimerRef.current) window.clearTimeout(powerToastTimerRef.current);
        powerToastTimerRef.current = window.setTimeout(() => setPowerToast(null), 2800);
      }),
      listen<ClipboardItem[]>("clipboard-updated", (e) => setClipboardItems(e.payload)),
      listen<AppConfig>("config-synced", (e) => setConfig(e.payload)),
      listen("open-settings", () => {
        setExpanded(true);
        setSettingsOpen(true);
      }),
      listen("toggle-expand", () => {
        setExpanded((prev) => !prev);
      }),
    ];

    return () => {
      mounted = false;
      unlisteners.forEach((p) => p.then((fn) => fn()));
    };
  }, [flashVolumeHud]);

  // Real-time Windows desktop backdrop capture loop
  useEffect(() => {
    if (!config.liveBackdrop) return;
    let cancelled = false;
    let inFlight = false;
    const intervalMs = Math.max(50, Math.round(1000 / Math.max(4, config.backdropFps)));

    const captureFrame = async () => {
      if (cancelled || inFlight) return;
      inFlight = true;
      try {
        const buffer = await invoke<ArrayBuffer>("capture_backdrop", {
          width: BACKDROP_W,
          height: BACKDROP_H,
        });
        if (cancelled) return;
        const canvas = offscreenCanvasRef.current;
        if (canvas && buffer && buffer.byteLength === BACKDROP_W * BACKDROP_H * 4) {
          const ctx = canvas.getContext("2d");
          if (ctx) {
            const imgData = new ImageData(
              new Uint8ClampedArray(buffer),
              BACKDROP_W,
              BACKDROP_H
            );
            ctx.putImageData(imgData, 0, 0);
            setBackdropTick((t) => (t + 1) % 100000);
          }
        }
      } catch {
        // Fallback silently to translucent CSS glass
      } finally {
        inFlight = false;
      }
    };

    captureFrame();
    const id = window.setInterval(captureFrame, intervalMs);
    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, [config.liveBackdrop, config.backdropFps]);

  // Synchronize interactive hit-rects to Rust for seamless click-through
  const syncHitRects = useCallback(() => {
    const rects: HitRect[] = [];
    if (islandRef.current) {
      const r = islandRef.current.getBoundingClientRect();
      rects.push({ x: r.left, y: r.top, width: r.width, height: r.height });
    }
    if (settingsOpen && drawerRef.current) {
      const r = drawerRef.current.getBoundingClientRect();
      rects.push({ x: r.left, y: r.top, width: r.width, height: r.height });
    }
    if (rects.length > 0) {
      invoke("update_hit_rects", { rects }).catch(() => {});
    }
  }, [settingsOpen]);

  useEffect(() => {
    syncHitRects();
    const t1 = window.setTimeout(syncHitRects, 120);
    const t2 = window.setTimeout(syncHitRects, 480);

    const ro = new ResizeObserver(() => syncHitRects());
    if (islandRef.current) ro.observe(islandRef.current);
    if (drawerRef.current) ro.observe(drawerRef.current);

    return () => {
      window.clearTimeout(t1);
      window.clearTimeout(t2);
      ro.disconnect();
    };
  }, [expanded, settingsOpen, volumeHudActive, powerToast, config, media.hasSession, syncHitRects]);

  // Auto-collapse when mouse leaves (unless Settings is open)
  const scheduleCollapse = useCallback(() => {
    if (collapseTimerRef.current) window.clearTimeout(collapseTimerRef.current);
    if (config.autoCollapseMs <= 0 || settingsOpen) return;
    collapseTimerRef.current = window.setTimeout(() => {
      if (!hoveredRef.current && !settingsOpen) {
        setExpanded(false);
      }
    }, config.autoCollapseMs);
  }, [config.autoCollapseMs, settingsOpen]);

  const handleMouseEnter = () => {
    hoveredRef.current = true;
    if (collapseTimerRef.current) window.clearTimeout(collapseTimerRef.current);
  };

  const handleMouseLeave = () => {
    hoveredRef.current = false;
    if (expanded && !settingsOpen) {
      scheduleCollapse();
    }
  };

  const handleWheel: React.WheelEventHandler<HTMLDivElement> = (e) => {
    // Allow natural scrolling inside clipboard list when expanded on clipboard tab
    if (expanded && activeTab === "clipboard") return;
    e.preventDefault();
    const delta = e.deltaY < 0 ? 4 : -4;
    invoke<VolumeState>("adjust_volume", { delta })
      .then((next) => {
        setVolume(next);
        if (!expanded) flashVolumeHud();
      })
      .catch(() => {});
  };

  const handleConfigUpdate = useCallback((patch: Partial<AppConfig>) => {
    setConfig((prev) => {
      const merged = { ...prev, ...patch };
      if (saveDebounceRef.current) window.clearTimeout(saveDebounceRef.current);
      saveDebounceRef.current = window.setTimeout(() => {
        invoke("save_config", { newConfig: merged }).catch(console.error);
      }, 120);
      return merged;
    });
  }, []);

  const handleResetConfig = useCallback(() => {
    invoke<AppConfig>("reset_config")
      .then((cfg) => setConfig(cfg))
      .catch(console.error);
  }, []);

  const setFocusable = useCallback((focusable: boolean) => {
    invoke("set_focusable", { focusable }).catch(() => {});
  }, []);

  const filteredClipboard = useMemo(() => {
    const q = clipQuery.trim().toLowerCase();
    if (!q) return clipboardItems;
    return clipboardItems.filter((item) => item.content.toLowerCase().includes(q));
  }, [clipboardItems, clipQuery]);

  const showPowerHud = !expanded && powerToast !== null;
  const showVolHud = !expanded && !showPowerHud && volumeHudActive;

  const shellModeClass = expanded
    ? "expanded"
    : showPowerHud
      ? "power-hud"
      : showVolHud
        ? "volume-hud"
        : "collapsed";

  const dockClass =
    config.dockPosition === "top-left"
      ? "dock-left"
      : config.dockPosition === "top-right"
        ? "dock-right"
        : "";

  const activeTimerBadge = timerRunning
    ? formatDuration(timerSeconds)
    : stopwatchRunning
      ? formatDuration(stopwatchSeconds)
      : null;

  return (
    <div className={`stage ${dockClass}`}>
      {/* SVG Optical Liquid Glass Refraction Filter */}
      <svg width="0" height="0" style={{ position: "absolute" }} aria-hidden="true">
        <defs>
          <filter id="liquid-glass-refract" x="-5%" y="-5%" width="110%" height="110%">
            <feTurbulence
              type="fractalNoise"
              baseFrequency="0.014 0.022"
              numOctaves="2"
              seed="4"
              result="noise"
            />
            <feDisplacementMap
              in="SourceGraphic"
              in2="noise"
              scale="10"
              xChannelSelector="R"
              yChannelSelector="G"
            />
          </filter>
        </defs>
      </svg>

      {/* MAIN DYNAMIC ISLAND CAPSULE */}
      <LiquidSurface
        preset={config.glassPreset}
        liveBackdrop={config.liveBackdrop}
        refractionEnabled={config.refractionEnabled}
        ambientGlow={config.ambientGlow}
        ambientImage={media.hasSession ? media.thumbnail : null}
        scale={config.scale}
        className={`island-shell ${shellModeClass}`}
        style={{ transform: `scale(${config.scale})` }}
        backdropCanvasSource={offscreenCanvasRef.current}
        backdropTick={backdropTick}
        containerRef={islandRef}
        onMouseEnter={handleMouseEnter}
        onMouseLeave={handleMouseLeave}
        onWheel={handleWheel}
        onClick={() => {
          if (!expanded) {
            setExpanded(true);
            setVolumeHudActive(false);
          }
        }}
      >
        {/* 1. CHARGER POWER TOAST */}
        {showPowerHud && powerToast && (
          <div className="hud-bar" style={{ justifyContent: "space-between" }}>
            <div style={{ display: "flex", alignItems: "center", gap: 9 }}>
              <Zap
                size={16}
                style={{ color: powerToast.isCharging ? "#4ade80" : "#fb923c" }}
              />
              <span style={{ fontSize: 12.5, fontWeight: 600 }}>
                {powerToast.isCharging ? "Charging Connected" : "On Battery Power"}
              </span>
            </div>
            <span
              className="hud-value"
              style={{ color: powerToast.isCharging ? "#4ade80" : "#fff" }}
            >
              {powerToast.batteryPercent}%
            </span>
          </div>
        )}

        {/* 2. VOLUME FLYOUT HUD */}
        {showVolHud && (
          <div className="hud-bar" onClick={(e) => e.stopPropagation()}>
            <button
              className="hud-icon-btn"
              onClick={() =>
                invoke<VolumeState>("toggle_mute").then(setVolume).catch(() => {})
              }
            >
              {volume.muted || volume.level === 0 ? (
                <VolumeX size={14} />
              ) : (
                <Volume2 size={14} />
              )}
            </button>
            <div className="hud-track-wrap">
              <input
                type="range"
                className="glass-slider"
                min={0}
                max={100}
                value={volume.muted ? 0 : volume.level}
                onChange={(e) => {
                  const val = Number(e.target.value);
                  setVolume({ level: val, muted: val === 0 });
                  invoke<VolumeState>("set_volume", { level: val }).catch(() => {});
                  flashVolumeHud();
                }}
              />
            </div>
            <span className="hud-value">{volume.muted ? "Mute" : `${volume.level}%`}</span>
          </div>
        )}

        {/* 3. COLLAPSED IDLE PILL */}
        {!expanded && !showPowerHud && !showVolHud && (
          <div className="idle-bar" title="Click to expand • Scroll to adjust volume">
            {config.showMediaInIdle && media.hasSession && (
              <>
                <div className="idle-media-chip">
                  {media.thumbnail ? (
                    <img src={media.thumbnail} alt="" className="idle-thumb" />
                  ) : (
                    <div className="idle-thumb-fallback">
                      <Music size={12} />
                    </div>
                  )}
                  <span className="idle-track-title">
                    {media.title || media.appName || "Now Playing"}
                  </span>
                </div>
                <div className={`eq-bars ${media.isPlaying ? "playing" : ""}`}>
                  <span />
                  <span />
                  <span />
                  <span />
                </div>
              </>
            )}

            {activeTimerBadge && (
              <span className="idle-pill-badge timer-live">
                <Timer size={11} />
                {activeTimerBadge}
              </span>
            )}

            {config.showClock && (
              <>
                {config.showMediaInIdle && media.hasSession && <span className="idle-divider" />}
                <span className="idle-clock">{formatClock(now, config.clock24h)}</span>
              </>
            )}

            {config.showBattery && stats.hasBattery && (
              <span
                className={`idle-pill-badge ${stats.isCharging ? "charging" : ""}`}
              >
                {stats.isCharging ? (
                  <BatteryCharging size={13} />
                ) : (
                  <BatteryFull size={13} />
                )}
                {stats.batteryPercent}%
              </span>
            )}

            {config.showSysStats && (
              <span className="idle-stats">
                <Cpu size={11} />
                {stats.cpuPercent}% · {stats.ramPercent}%
              </span>
            )}

            {!config.showClock &&
              !(config.showMediaInIdle && media.hasSession) &&
              !activeTimerBadge &&
              !config.showSysStats && (
                <span className="idle-clock" style={{ color: "var(--accent)" }}>
                  Dynamic Rust
                </span>
              )}
          </div>
        )}

        {/* 4. EXPANDED LIQUID GLASS CAPSULE */}
        {expanded && (
          <div className="expanded-layout" onClick={(e) => e.stopPropagation()}>
            <div className="island-header">
              <div className="tab-pills">
                {config.enabledTabs.includes("media") && (
                  <button
                    className={`tab-pill ${activeTab === "media" ? "active" : ""}`}
                    onClick={() => setActiveTab("media")}
                  >
                    <Music size={12} />
                    Media
                  </button>
                )}
                {config.enabledTabs.includes("timer") && (
                  <button
                    className={`tab-pill ${activeTab === "timer" ? "active" : ""}`}
                    onClick={() => setActiveTab("timer")}
                  >
                    <Timer size={12} />
                    Timer
                  </button>
                )}
                {config.enabledTabs.includes("apps") && (
                  <button
                    className={`tab-pill ${activeTab === "apps" ? "active" : ""}`}
                    onClick={() => setActiveTab("apps")}
                  >
                    <Grid size={12} />
                    Apps
                  </button>
                )}
                {config.enabledTabs.includes("clipboard") && (
                  <button
                    className={`tab-pill ${activeTab === "clipboard" ? "active" : ""}`}
                    onClick={() => setActiveTab("clipboard")}
                  >
                    <ClipboardList size={12} />
                    Clip
                  </button>
                )}
              </div>

              <div className="header-actions">
                <button
                  className={`icon-glass-btn ${settingsOpen ? "active" : ""}`}
                  title="Customize Liquid Glass & Modules"
                  onClick={() => setSettingsOpen((prev) => !prev)}
                >
                  <Settings size={13} />
                </button>
                <button
                  className="icon-glass-btn"
                  title="Collapse Island"
                  onClick={() => {
                    setSettingsOpen(false);
                    setExpanded(false);
                    setFocusable(false);
                  }}
                >
                  <ChevronDown size={14} style={{ transform: "rotate(180deg)" }} />
                </button>
              </div>
            </div>

            <div className="tab-body">
              {/* MEDIA TAB */}
              {activeTab === "media" && (
                <div className="media-card">
                  <div className="media-top">
                    {media.thumbnail ? (
                      <img src={media.thumbnail} alt="" className="album-art" />
                    ) : (
                      <div className="album-art-placeholder">
                        <Music size={26} />
                      </div>
                    )}

                    <div className="media-meta">
                      <div className="media-source-row">
                        <span className="source-badge">
                          {media.hasSession ? media.appName || "Media" : "Standby"}
                        </span>
                        {media.sessionCount > 1 && (
                          <button
                            className="session-switch-btn"
                            onClick={() =>
                              invoke("media_action", { action: "switch", value: 1 })
                            }
                          >
                            Source {media.sessionIndex + 1}/{media.sessionCount}
                          </button>
                        )}
                      </div>
                      <div className="media-title">
                        {media.hasSession
                          ? media.title || "Unknown Track"
                          : "No Active Media"}
                      </div>
                      <div className="media-artist">
                        {media.hasSession
                          ? media.artist || media.album || "Playing on Windows"
                          : "Play Spotify, YouTube, Edge, or VLC to control here"}
                      </div>
                    </div>

                    <div className={`eq-bars ${media.isPlaying ? "playing" : ""}`}>
                      <span />
                      <span />
                      <span />
                      <span />
                    </div>
                  </div>

                  <div className="seek-row">
                    <span className="time-label">{formatDuration(displayPosition)}</span>
                    <input
                      type="range"
                      className="glass-slider"
                      min={0}
                      max={Math.max(media.durationSecs, 1)}
                      step={1}
                      value={Math.min(displayPosition, Math.max(media.durationSecs, 1))}
                      disabled={!media.hasSession || media.durationSecs <= 0}
                      onMouseDown={() => setIsSeeking(true)}
                      onChange={(e) => setDisplayPosition(Number(e.target.value))}
                      onMouseUp={(e) => {
                        const target = Number((e.target as HTMLInputElement).value);
                        setIsSeeking(false);
                        invoke("media_action", { action: "seek", value: target });
                      }}
                    />
                    <span className="time-label right">
                      {formatDuration(media.durationSecs)}
                    </span>
                  </div>

                  <div className="media-controls-row">
                    <div className="transport-group">
                      <button
                        className="transport-btn"
                        onClick={() => invoke("media_action", { action: "prev" })}
                        title="Previous"
                      >
                        <SkipBack size={15} />
                      </button>
                      <button
                        className="transport-btn primary"
                        onClick={() => invoke("media_action", { action: "toggle" })}
                        title={media.isPlaying ? "Pause" : "Play"}
                      >
                        {media.isPlaying ? <Pause size={16} /> : <Play size={16} />}
                      </button>
                      <button
                        className="transport-btn"
                        onClick={() => invoke("media_action", { action: "next" })}
                        title="Next"
                      >
                        <SkipForward size={15} />
                      </button>
                    </div>

                    <div className="mini-volume-inline">
                      <button
                        className="hud-icon-btn"
                        style={{ width: 25, height: 25 }}
                        onClick={() =>
                          invoke<VolumeState>("toggle_mute").then(setVolume).catch(() => {})
                        }
                        title="Mute / Unmute"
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
                          setVolume({ level: val, muted: val === 0 });
                          invoke<VolumeState>("set_volume", { level: val }).catch(() => {});
                        }}
                      />
                    </div>
                  </div>
                </div>
              )}

              {/* TIMER / STOPWATCH TAB */}
              {activeTab === "timer" && (
                <div className="timer-card">
                  <div className="timer-top-row">
                    <div className="timer-mode-switch">
                      <button
                        className={`timer-mode-btn ${timerMode === "timer" ? "active" : ""}`}
                        onClick={() => setTimerMode("timer")}
                      >
                        Timer
                      </button>
                      <button
                        className={`timer-mode-btn ${timerMode === "stopwatch" ? "active" : ""}`}
                        onClick={() => setTimerMode("stopwatch")}
                      >
                        Stopwatch
                      </button>
                    </div>
                    <span style={{ fontSize: 11, opacity: 0.7 }}>
                      {timerRunning || stopwatchRunning ? "Live in pill" : "Ready"}
                    </span>
                  </div>

                  <div
                    className={`timer-display ${timerMode === "timer" && timerSeconds === 0 ? "done" : ""}`}
                  >
                    {timerMode === "timer"
                      ? formatDuration(timerSeconds)
                      : formatDuration(stopwatchSeconds)}
                  </div>

                  <div className="timer-bottom-row">
                    {timerMode === "timer" ? (
                      <div className="preset-chips">
                        {[
                          { label: "1m", secs: 60 },
                          { label: "5m", secs: 300 },
                          { label: "15m", secs: 900 },
                          { label: "25m", secs: 1500 },
                        ].map((p) => (
                          <button
                            key={p.label}
                            className="chip-btn"
                            onClick={() => {
                              setTimerRunning(false);
                              setTimerSeconds(p.secs);
                            }}
                          >
                            {p.label}
                          </button>
                        ))}
                      </div>
                    ) : (
                      <span style={{ fontSize: 11.5, opacity: 0.65 }}>
                        Elapsed time tracker
                      </span>
                    )}

                    <div className="transport-group">
                      <button
                        className="transport-btn"
                        onClick={() => {
                          if (timerMode === "timer") {
                            setTimerRunning(false);
                            setTimerSeconds(300);
                          } else {
                            setStopwatchRunning(false);
                            setStopwatchSeconds(0);
                          }
                        }}
                        title="Reset"
                      >
                        <RotateCcw size={14} />
                      </button>
                      <button
                        className="transport-btn primary"
                        onClick={() => {
                          if (timerMode === "timer") {
                            if (timerSeconds === 0) setTimerSeconds(300);
                            setTimerRunning((r) => !r);
                          } else {
                            setStopwatchRunning((r) => !r);
                          }
                        }}
                      >
                        {(timerMode === "timer" ? timerRunning : stopwatchRunning) ? (
                          <Pause size={15} />
                        ) : (
                          <Play size={15} />
                        )}
                      </button>
                    </div>
                  </div>
                </div>
              )}

              {/* QUICK APPS TAB */}
              {activeTab === "apps" && (
                <div className="apps-grid">
                  {config.quickApps.slice(0, 10).map((app) => (
                    <button
                      key={app.id}
                      className="app-tile"
                      title={app.target}
                      onClick={() => {
                        invoke("launch_app", { target: app.target }).catch(console.error);
                      }}
                    >
                      <div className="app-tile-icon">
                        {renderAppIcon(app.icon, app.color)}
                      </div>
                      <span className="app-tile-name">{app.name}</span>
                    </button>
                  ))}
                  {config.quickApps.length < 10 && (
                    <button
                      className="app-tile"
                      onClick={() => setSettingsOpen(true)}
                      title="Add custom shortcut in Studio"
                    >
                      <div className="app-tile-icon">
                        <Settings size={16} style={{ opacity: 0.75 }} />
                      </div>
                      <span className="app-tile-name">Customize</span>
                    </button>
                  )}
                </div>
              )}

              {/* CLIPBOARD HISTORY TAB */}
              {activeTab === "clipboard" && (
                <div className="clipboard-panel">
                  <div className="clip-toolbar">
                    <input
                      className="glass-input"
                      placeholder="Filter copied text & links..."
                      value={clipQuery}
                      onFocus={() => setFocusable(true)}
                      onBlur={() => setFocusable(false)}
                      onChange={(e) => setClipQuery(e.target.value)}
                    />
                    <button
                      className="danger-pill-btn"
                      onClick={() => invoke("clear_clipboard_history")}
                      title="Clear history"
                    >
                      Clear
                    </button>
                  </div>

                  <div className="clip-list">
                    {filteredClipboard.length === 0 ? (
                      <div className="empty-hint">
                        Copy any text or URL on Windows — it appears here automatically.
                      </div>
                    ) : (
                      filteredClipboard.map((item) => (
                        <div
                          key={item.id}
                          className="clip-item"
                          onClick={() => {
                            invoke("copy_clipboard_item", { text: item.content }).then(() => {
                              setCopiedId(item.id);
                              window.setTimeout(() => setCopiedId(null), 1200);
                            });
                          }}
                        >
                          <span className="clip-badge">{item.kind}</span>
                          <span className="clip-text">{item.content}</span>
                          {copiedId === item.id ? (
                            <Check size={13} style={{ color: "#4ade80", flexShrink: 0 }} />
                          ) : (
                            <button
                              className="icon-glass-btn"
                              style={{ width: 22, height: 22 }}
                              onClick={(e) => {
                                e.stopPropagation();
                                invoke("remove_clipboard_item", { id: item.id });
                              }}
                            >
                              <Trash2 size={11} />
                            </button>
                          )}
                        </div>
                      ))
                    )}
                  </div>
                </div>
              )}
            </div>
          </div>
        )}
      </LiquidSurface>

      {/* EMBEDDED LIQUID GLASS CUSTOMIZATION STUDIO */}
      {settingsOpen && (
        <SettingsDrawer
          config={config}
          onUpdate={handleConfigUpdate}
          onReset={handleResetConfig}
          onClose={() => {
            setSettingsOpen(false);
            setFocusable(false);
          }}
          onFocusInput={setFocusable}
          backdropCanvasSource={offscreenCanvasRef.current}
          backdropTick={backdropTick}
          drawerRef={drawerRef}
        />
      )}
    </div>
  );
}

export default App;
