import React, { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Cpu,
  Gauge,
  Music,
  Pause,
  Play,
  Settings,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
} from "lucide-react";
import {
  AppConfig,
  applyVisualThemeVars,
  DEFAULT_CONFIG,
  HardwareProfile,
  HitRect,
  MediaInfo,
  SystemStats,
  VolumeState,
} from "./types";
import { LiquidSurface } from "./components/LiquidSurface";
import { SettingsDrawer } from "./components/SettingsDrawer";
import { DockBar } from "./components/DockBar";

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

function IslandApp() {
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [hardware, setHardware] = useState<HardwareProfile | null>(null);
  const [liveFps, setLiveFps] = useState(0);
  const [expanded, setExpanded] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [dropletAnim, setDropletAnim] = useState<"idle" | "open" | "close">("idle");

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
    thumbnailId: 0,
    sessionIndex: 0,
    sessionCount: 0,
  });
  const [displayPosition, setDisplayPosition] = useState(0);
  const [isSeeking, setIsSeeking] = useState(false);

  const [volume, setVolume] = useState<VolumeState>({ level: 50, muted: false });
  const [volumeHudActive, setVolumeHudActive] = useState(false);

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

  const idleSizerRef = useRef<HTMLDivElement>(null);
  const [idleWidth, setIdleWidth] = useState(178);

  const configRef = useRef<AppConfig>(DEFAULT_CONFIG);
  const hoveredRef = useRef(false);
  const settingsOpenRef = useRef(false);
  const isSeekingRef = useRef(false);
  const seekHoldUntilRef = useRef(0);
  const seekTrackRef = useRef<HTMLDivElement>(null);

  const hoverOpenTimerRef = useRef<number | null>(null);
  const collapseTimerRef = useRef<number | null>(null);
  const dropletTimerRef = useRef<number | null>(null);
  const volumeHudTimerRef = useRef<number | null>(null);
  const saveDebounceRef = useRef<number | null>(null);

  const islandRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    configRef.current = config;
    applyVisualThemeVars(config);
  }, [config]);

  useEffect(() => {
    settingsOpenRef.current = settingsOpen;
  }, [settingsOpen]);

  useEffect(() => {
    isSeekingRef.current = isSeeking;
  }, [isSeeking]);

  // Signal WebView2 native memory hint whenever Island collapses to idle vs expands
  useEffect(() => {
    const id = window.setTimeout(() => {
      invoke("set_idle_memory_hint", { label: "island", idle: !expanded }).catch(() => {});
    }, expanded ? 0 : 750);
    return () => window.clearTimeout(id);
  }, [expanded]);

  const triggerDroplet = useCallback((kind: "open" | "close") => {
    if (configRef.current.reduceMotion) {
      setDropletAnim("idle");
      return;
    }
    setDropletAnim(kind);
    if (dropletTimerRef.current) window.clearTimeout(dropletTimerRef.current);
    const dur = Math.round(520 / Math.max(0.3, configRef.current.animationSpeed || 1));
    dropletTimerRef.current = window.setTimeout(() => setDropletAnim("idle"), dur);
  }, []);

  const setExpandedSmooth = useCallback(
    (next: boolean) => {
      setExpanded((prev) => {
        if (prev === next) return prev;
        triggerDroplet(next ? "open" : "close");
        return next;
      });
    },
    [triggerDroplet]
  );

  // Zero-idle-cost rAF FPS meter: ONLY runs while Studio is open or user enables Live FPS badge!
  const measureFps = (expanded && settingsOpen) || config.showFpsOverlay;
  useEffect(() => {
    if (!measureFps) return;
    let rafId = 0;
    let frames = 0;
    let lastSample = performance.now();

    const tick = (nowTs: number) => {
      frames += 1;
      const elapsed = nowTs - lastSample;
      if (elapsed >= 500) {
        setLiveFps(Math.round((frames * 1000) / elapsed));
        frames = 0;
        lastSample = nowTs;
      }
      rafId = window.requestAnimationFrame(tick);
    };
    rafId = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(rafId);
  }, [measureFps]);

  // Refresh hardware profile & App RAM whenever Studio opens
  const refreshHardware = useCallback(() => {
    invoke<HardwareProfile>("get_hardware_profile")
      .then(setHardware)
      .catch(() => {});
  }, []);

  useEffect(() => {
    if (!(expanded && settingsOpen)) return;
    refreshHardware();
    const id = window.setInterval(refreshHardware, 2000);
    return () => window.clearInterval(id);
  }, [expanded, settingsOpen, refreshHardware]);

  useEffect(() => {
    const id = window.setInterval(() => setNow(new Date()), 15000);
    return () => window.clearInterval(id);
  }, []);

  // Sync live timeline from Rust unless user is currently scrubbing or just sought
  useEffect(() => {
    if (!isSeeking && Date.now() > seekHoldUntilRef.current) {
      setDisplayPosition(media.positionSecs);
    }
  }, [media.positionSecs, isSeeking]);

  useEffect(() => {
    if (!media.isPlaying || isSeeking || !expanded || settingsOpen) return;
    const id = window.setInterval(() => {
      setDisplayPosition((prev) =>
        media.durationSecs > 0 ? Math.min(prev + 1, media.durationSecs) : prev + 1
      );
    }, 1000);
    return () => window.clearInterval(id);
  }, [media.isPlaying, media.durationSecs, isSeeking, expanded, settingsOpen]);

  const flashVolumeHud = useCallback(() => {
    if (!configRef.current.showVolumeHud) return;
    setVolumeHudActive(true);
    if (volumeHudTimerRef.current) window.clearTimeout(volumeHudTimerRef.current);
    volumeHudTimerRef.current = window.setTimeout(() => {
      setVolumeHudActive(false);
    }, 1800);
  }, []);

  const scheduleImmediateCollapse = useCallback(() => {
    if (collapseTimerRef.current) window.clearTimeout(collapseTimerRef.current);
    if (settingsOpenRef.current || isSeekingRef.current) return;
    const delay = configRef.current.autoCollapseMs;
    if (delay === 0) return; // Manual collapse mode
    collapseTimerRef.current = window.setTimeout(() => {
      if (!hoveredRef.current && !settingsOpenRef.current && !isSeekingRef.current) {
        setExpandedSmooth(false);
      }
    }, Math.max(80, delay));
  }, [setExpandedSmooth]);

  // Mount-only IPC setup (no listener churn when config updates!)
  useEffect(() => {
    let mounted = true;

    (async () => {
      try {
        const [cfg, med, vol, sys, hw] = await Promise.all([
          invoke<AppConfig>("get_config"),
          invoke<MediaInfo>("get_media"),
          invoke<VolumeState>("get_volume"),
          invoke<SystemStats>("get_system_stats"),
          invoke<HardwareProfile>("get_hardware_profile"),
        ]);
        if (!mounted) return;
        setConfig(cfg);
        setMedia(med);
        setVolume(vol);
        setStats(sys);
        setHardware(hw);
      } catch (err) {
        console.error("Init error:", err);
      }
    })();

    const unlisteners: Promise<() => void>[] = [
      listen<MediaInfo>("media-updated", (e) => {
        const next = e.payload;
        setMedia((prev) => ({
          ...next,
          // Keep cached base64 artwork when Rust omitted it on 1-second timeline ticks!
          thumbnail:
            next.thumbnail !== null
              ? next.thumbnail
              : next.thumbnailId !== 0 && next.thumbnailId === prev.thumbnailId
                ? prev.thumbnail
                : null,
        }));
      }),
      listen<VolumeState>("volume-changed", (e) => {
        setVolume(e.payload);
        flashVolumeHud();
      }),
      listen<SystemStats>("system-stats", (e) => setStats(e.payload)),
      listen<AppConfig>("config-synced", (e) => setConfig(e.payload)),
      listen("island-mouse-left", () => {
        hoveredRef.current = false;
        if (hoverOpenTimerRef.current) window.clearTimeout(hoverOpenTimerRef.current);
        scheduleImmediateCollapse();
      }),
      listen("open-settings", () => {
        setExpandedSmooth(true);
        setSettingsOpen(true);
      }),
      listen("toggle-expand", () => {
        setExpanded((prev) => {
          const next = !prev;
          if (!next) setSettingsOpen(false);
          triggerDroplet(next ? "open" : "close");
          return next;
        });
      }),
    ];

    return () => {
      mounted = false;
      unlisteners.forEach((p) => p.then((fn) => fn()));
    };
  }, [flashVolumeHud, scheduleImmediateCollapse, setExpandedSmooth, triggerDroplet]);

  useLayoutEffect(() => {
    if (!idleSizerRef.current) return;
    const measured = Math.ceil(idleSizerRef.current.getBoundingClientRect().width);
    if (measured > 60) {
      setIdleWidth(Math.min(Math.max(measured, 136), 410));
    }
  }, [
    config.showClock,
    config.clock24h,
    config.showSysStats,
    config.showMediaInIdle,
    config.showFpsOverlay,
    config.fontScale,
    config.fontFamily,
    media.hasSession,
    media.title,
    stats.cpuPercent,
    stats.ramPercent,
    liveFps,
    now,
  ]);

  const syncHitRects = useCallback(() => {
    if (!islandRef.current) return;
    const r = islandRef.current.getBoundingClientRect();
    const zoom = configRef.current.scale || 1;
    // Account for CSS zoom when computing viewport-relative hit rect
    const rects: HitRect[] = [
      {
        x: r.left * zoom,
        y: r.top * zoom,
        width: r.width * zoom,
        height: r.height * zoom,
      },
    ];
    invoke("update_hit_rects", { label: "island", rects }).catch(() => {});
  }, []);

  useEffect(() => {
    syncHitRects();
    const t1 = window.setTimeout(syncHitRects, 120);
    const t2 = window.setTimeout(syncHitRects, 520);

    const ro = new ResizeObserver(syncHitRects);
    if (islandRef.current) ro.observe(islandRef.current);

    return () => {
      window.clearTimeout(t1);
      window.clearTimeout(t2);
      ro.disconnect();
    };
  }, [expanded, settingsOpen, volumeHudActive, config, idleWidth, syncHitRects]);

  const handleMouseEnter = () => {
    hoveredRef.current = true;
    if (collapseTimerRef.current) window.clearTimeout(collapseTimerRef.current);
    if (!expanded && configRef.current.hoverToOpen) {
      if (hoverOpenTimerRef.current) window.clearTimeout(hoverOpenTimerRef.current);
      const delay = Math.max(0, configRef.current.hoverOpenDelayMs);
      hoverOpenTimerRef.current = window.setTimeout(() => {
        if (hoveredRef.current) {
          setVolumeHudActive(false);
          setExpandedSmooth(true);
        }
      }, delay);
    }
  };

  const handleMouseLeave = () => {
    hoveredRef.current = false;
    if (hoverOpenTimerRef.current) window.clearTimeout(hoverOpenTimerRef.current);
    if (expanded && !settingsOpen) {
      scheduleImmediateCollapse();
    }
  };

  const handleShellClick = () => {
    if (!expanded) {
      setVolumeHudActive(false);
      setExpandedSmooth(true);
    }
  };

  const handleWheel: React.WheelEventHandler<HTMLDivElement> = (e) => {
    if (settingsOpen) return;
    e.preventDefault();
    const delta = e.deltaY < 0 ? 4 : -4;
    invoke<VolumeState>("adjust_volume", { delta })
      .then((next) => {
        setVolume(next);
        if (!expanded) flashVolumeHud();
      })
      .catch(() => {});
  };

  const calcSeekSecs = (clientX: number): number => {
    const track = seekTrackRef.current;
    if (!track || media.durationSecs <= 0) return 0;
    const rect = track.getBoundingClientRect();
    const zoom = configRef.current.scale || 1;
    const scaledX = clientX / zoom;
    const ratio = Math.max(0, Math.min(1, (scaledX - rect.left) / Math.max(rect.width, 1)));
    return Math.round(ratio * media.durationSecs);
  };

  const handleSeekPointerDown: React.PointerEventHandler<HTMLDivElement> = (e) => {
    if (!media.hasSession || media.durationSecs <= 0) return;
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    setIsSeeking(true);
    setDisplayPosition(calcSeekSecs(e.clientX));
  };

  const handleSeekPointerMove: React.PointerEventHandler<HTMLDivElement> = (e) => {
    if (!isSeeking || media.durationSecs <= 0) return;
    e.stopPropagation();
    setDisplayPosition(calcSeekSecs(e.clientX));
  };

  const handleSeekPointerUp: React.PointerEventHandler<HTMLDivElement> = (e) => {
    if (!isSeeking) return;
    e.stopPropagation();
    const target = calcSeekSecs(e.clientX);
    setDisplayPosition(target);
    setIsSeeking(false);
    seekHoldUntilRef.current = Date.now() + 1200;
    invoke("media_action", { action: "seek", value: target }).catch(console.error);
  };

  const handleConfigUpdate = useCallback((patch: Partial<AppConfig>) => {
    setConfig((prev) => {
      const merged = { ...prev, ...patch };
      if (saveDebounceRef.current) window.clearTimeout(saveDebounceRef.current);
      saveDebounceRef.current = window.setTimeout(() => {
        invoke("save_config", { newConfig: merged })
          .then(() => {
            invoke<HardwareProfile>("get_hardware_profile").then(setHardware).catch(() => {});
          })
          .catch(console.error);
      }, 90);
      return merged;
    });
  }, []);

  const handleResetConfig = useCallback(() => {
    invoke<AppConfig>("reset_config")
      .then((cfg) => {
        setConfig(cfg);
        refreshHardware();
      })
      .catch(console.error);
  }, [refreshHardware]);

  const handleTrimMemory = useCallback(() => {
    invoke<number>("trim_memory")
      .then((ramMb) => {
        setHardware((prev) => (prev ? { ...prev, appRamMb: ramMb } : prev));
      })
      .catch(() => {});
  }, []);

  const setFocusable = useCallback((focusable: boolean) => {
    invoke("set_focusable", { label: "island", focusable }).catch(() => {});
  }, []);

  const showVolHud = !expanded && volumeHudActive;
  const showNowPlaying = expanded && !settingsOpen;
  const showStudio = expanded && settingsOpen;

  const shellDimensions: React.CSSProperties = showStudio
    ? { width: 504, height: 396, borderRadius: 28 }
    : showNowPlaying
      ? { width: 448, height: 192, borderRadius: 30 }
      : showVolHud
        ? { width: 288, height: 46, borderRadius: 24 }
        : { width: idleWidth, height: 38, borderRadius: 22 };

  const dropletClass =
    dropletAnim === "open"
      ? "droplet-open"
      : dropletAnim === "close"
        ? "droplet-close"
        : "";

  const dockClass =
    config.dockPosition === "top-left"
      ? "dock-left"
      : config.dockPosition === "top-right"
        ? "dock-right"
        : "";

  const progressPct =
    media.durationSecs > 0
      ? Math.max(0, Math.min(100, (displayPosition / media.durationSecs) * 100))
      : 0;

  const renderIdleContent = () => (
    <div className="idle-bar">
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

      {config.showClock && (
        <>
          {config.showMediaInIdle && media.hasSession && <span className="idle-divider" />}
          <span className="idle-clock">{formatClock(now, config.clock24h)}</span>
        </>
      )}

      {config.showSysStats && (
        <span className="idle-stats">
          <Cpu size={11} />
          {stats.cpuPercent}% · {stats.ramPercent}%
        </span>
      )}

      {config.showFpsOverlay && (
        <span className="idle-stats fps-chip">
          <Gauge size={11} />
          {liveFps || hardware?.effectiveFpsTarget || 60}Hz
        </span>
      )}

      {!config.showClock &&
        !(config.showMediaInIdle && media.hasSession) &&
        !config.showSysStats &&
        !config.showFpsOverlay && (
          <span className="idle-clock" style={{ color: "var(--accent)" }}>
            Dynamic Rust
          </span>
        )}
    </div>
  );

  // Use CSS `zoom` (native DirectWrite re-rasterization) instead of `transform: scale()` so text NEVER pixelates!
  const zoomStyle = { zoom: config.scale } as React.CSSProperties;

  return (
    <div className={`stage ${dockClass}`}>
      <div className="idle-sizer" ref={idleSizerRef}>
        {renderIdleContent()}
      </div>

      <div className="island-scale-wrap" style={zoomStyle}>
        <LiquidSurface
          preset={config.glassPreset}
          ambientGlow={config.ambientGlow && !showStudio}
          ambientImage={media.hasSession ? media.thumbnail : null}
          className={`island-shell ${expanded ? "expanded" : "collapsed"} ${dropletClass}`}
          style={shellDimensions}
          containerRef={islandRef}
          onMouseEnter={handleMouseEnter}
          onMouseLeave={handleMouseLeave}
          onWheel={handleWheel}
          onClick={handleShellClick}
        >
          {/* Volume Flyout HUD */}
          <div
            className={`island-layer ${showVolHud ? "visible" : "hidden"}`}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="hud-bar">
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
              <span className="hud-value">
                {volume.muted ? "Mute" : `${volume.level}%`}
              </span>
            </div>
          </div>

          {/* Collapsed Idle Pill */}
          <div className={`island-layer ${!expanded && !showVolHud ? "visible" : "hidden"}`}>
            {renderIdleContent()}
          </div>

          {/* Expanded Single-View Now Playing Island */}
          <div
            className={`island-layer ${showNowPlaying ? "visible" : "hidden"}`}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="single-island-layout">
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
                    <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                      <span className="source-badge">
                        {media.hasSession ? media.appName || "Media" : "YouTube / Media"}
                      </span>
                      {media.sessionCount > 1 && (
                        <button
                          className="session-switch-btn"
                          onClick={() =>
                            invoke("media_action", { action: "switch", value: 1 })
                          }
                        >
                          {media.sessionIndex + 1}/{media.sessionCount}
                        </button>
                      )}
                    </div>

                    <button
                      className="icon-glass-btn"
                      style={{ width: 26, height: 26 }}
                      onClick={() => {
                        triggerDroplet("open");
                        setSettingsOpen(true);
                      }}
                    >
                      <Settings size={13} />
                    </button>
                  </div>

                  <div className="media-title">
                    {media.hasSession ? media.title || "Now Playing" : "Ready for Music"}
                  </div>
                  <div className="media-artist">
                    {media.hasSession
                      ? media.artist || media.album || "Playing on Windows"
                      : "Open YouTube, Spotify, or Edge to auto-connect"}
                  </div>
                </div>
              </div>

              <div className="seek-row">
                <span className="time-label">{formatDuration(displayPosition)}</span>
                <div
                  ref={seekTrackRef}
                  className={`liquid-seekbar ${media.durationSecs <= 0 ? "disabled" : ""} ${isSeeking ? "scrubbing" : ""}`}
                  onPointerDown={handleSeekPointerDown}
                  onPointerMove={handleSeekPointerMove}
                  onPointerUp={handleSeekPointerUp}
                  onPointerCancel={handleSeekPointerUp}
                >
                  <div className="liquid-seekbar-rail">
                    <div
                      className="liquid-seekbar-fill"
                      style={{ width: `${progressPct}%` }}
                    />
                    <div
                      className="liquid-seekbar-thumb"
                      style={{ left: `${progressPct}%` }}
                    />
                  </div>
                </div>
                <span className="time-label right">
                  {formatDuration(media.durationSecs)}
                </span>
              </div>

              <div className="media-controls-row">
                <div className="transport-group">
                  <button
                    className="transport-btn"
                    onClick={() => invoke("media_action", { action: "prev" })}
                  >
                    <SkipBack size={15} />
                  </button>
                  <button
                    className="transport-btn primary"
                    onClick={() => invoke("media_action", { action: "toggle" })}
                  >
                    {media.isPlaying ? <Pause size={16} /> : <Play size={16} />}
                  </button>
                  <button
                    className="transport-btn"
                    onClick={() => invoke("media_action", { action: "next" })}
                  >
                    <SkipForward size={15} />
                  </button>
                  <div
                    className={`eq-bars ${media.isPlaying ? "playing" : ""}`}
                    style={{ marginLeft: 4 }}
                  >
                    <span />
                    <span />
                    <span />
                    <span />
                  </div>
                </div>

                <div className="mini-volume-inline">
                  <button
                    className="hud-icon-btn"
                    style={{ width: 25, height: 25 }}
                    onClick={() =>
                      invoke<VolumeState>("toggle_mute").then(setVolume).catch(() => {})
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
                      setVolume({ level: val, muted: val === 0 });
                      invoke<VolumeState>("set_volume", { level: val }).catch(() => {});
                    }}
                  />
                </div>
              </div>
            </div>
          </div>

          {/* In-Capsule Dynamic Rust Studio */}
          <div
            className={`island-layer ${showStudio ? "visible" : "hidden"}`}
            onClick={(e) => e.stopPropagation()}
          >
            {showStudio && (
              <SettingsDrawer
                config={config}
                hardware={hardware}
                liveFps={liveFps}
                onUpdate={handleConfigUpdate}
                onReset={handleResetConfig}
                onTrimMemory={handleTrimMemory}
                onBack={() => {
                  triggerDroplet("close");
                  setSettingsOpen(false);
                  setFocusable(false);
                }}
                onCloseAll={() => {
                  setSettingsOpen(false);
                  setExpandedSmooth(false);
                  setFocusable(false);
                }}
                onFocusInput={setFocusable}
              />
            )}
          </div>
        </LiquidSurface>
      </div>
    </div>
  );
}

export function App() {
  const isDock =
    typeof window !== "undefined" &&
    new URLSearchParams(window.location.search).get("view") === "dock";

  return isDock ? <DockBar /> : <IslandApp />;
}

export default App;
