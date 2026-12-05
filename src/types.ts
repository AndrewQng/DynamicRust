export type GlassPreset = "liquid" | "frosted" | "smoked" | "crystal";
export type DockPosition = "top-center" | "top-left" | "top-right";
export type IslandTabId = "media" | "timer" | "apps" | "clipboard";
export type MemoryMode = "ultra-low" | "balanced" | "performance";
export type FontSharpness = "crisp" | "smooth" | "native";

export interface QuickApp {
  id: string;
  name: string;
  target: string;
  icon: string;
  color: string;
}

export interface HardwareProfile {
  detectedRefreshHz: number;
  effectiveFpsTarget: number;
  effectiveHitTestHz: number;
  cpuCores: number;
  totalRamGb: number;
  appRamMb: number;
  recommendedMemoryMode: MemoryMode;
  webviewArgsActive: string;
}

export interface AppConfig {
  glassPreset: GlassPreset;
  glassOpacity: number;
  specularIntensity: number;
  accentColor: string;
  dockPosition: DockPosition;
  topOffset: number;
  horizontalOffset: number;
  scale: number;
  hoverToOpen: boolean;
  hoverOpenDelayMs: number;
  instantCollapse: boolean;
  autoCollapseMs: number;
  clock24h: boolean;
  showClock: boolean;
  showBattery: boolean;
  showSysStats: boolean;
  showMediaInIdle: boolean;
  showVolumeHud: boolean;
  ambientGlow: boolean;
  enableIsland: boolean;
  enableDock: boolean;
  dockBottomOffset: number;
  dockIconSize: number;
  dockMagnification: number;
  dockShowRunningApps: boolean;
  dockShowDynamicPill: boolean;
  autoHideWinTaskbar: boolean;
  // Performance, Refresh Rate, Memory & Typography
  targetFps: number;
  hitTestHz: number;
  uncapFps: boolean;
  animationSpeed: number;
  reduceMotion: boolean;
  memoryMode: MemoryMode;
  fontFamily: string;
  fontScale: number;
  fontWeight: number;
  fontSharpness: FontSharpness;
  showFpsOverlay: boolean;
  enabledTabs: IslandTabId[];
  quickApps: QuickApp[];
}

export interface MediaInfo {
  hasSession: boolean;
  isPlaying: boolean;
  title: string;
  artist: string;
  album: string;
  appName: string;
  positionSecs: number;
  durationSecs: number;
  thumbnail: string | null;
  thumbnailId: number;
  sessionIndex: number;
  sessionCount: number;
}

export interface VolumeState {
  level: number;
  muted: boolean;
}

export interface SystemStats {
  hasBattery: boolean;
  batteryPercent: number;
  isCharging: boolean;
  cpuPercent: number;
  ramPercent: number;
  ramUsedGb: number;
  ramTotalGb: number;
  inputLang: string;
  isOnline: boolean;
}

export interface PowerEvent {
  isCharging: boolean;
  batteryPercent: number;
}

export interface ClipboardItem {
  id: string;
  content: string;
  kind: "url" | "text";
  timestamp: number;
}

export interface DockWindowItem {
  hwnd: number;
  title: string;
  appName: string;
  exePath: string;
  icon: string | null;
  isActive: boolean;
  isMinimized: boolean;
}

export interface InstalledApp {
  name: string;
  target: string;
  category: string;
  icon: string | null;
}

export interface HitRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export const DEFAULT_CONFIG: AppConfig = {
  glassPreset: "liquid",
  glassOpacity: 0.46,
  specularIntensity: 0.86,
  accentColor: "#38bdf8",
  dockPosition: "top-center",
  topOffset: 10,
  horizontalOffset: 0,
  scale: 1.0,
  hoverToOpen: true,
  hoverOpenDelayMs: 90,
  instantCollapse: true,
  autoCollapseMs: 120,
  clock24h: true,
  showClock: true,
  showBattery: true,
  showSysStats: false,
  showMediaInIdle: true,
  showVolumeHud: true,
  ambientGlow: true,
  enableIsland: true,
  enableDock: false,
  dockBottomOffset: 10,
  dockIconSize: 46,
  dockMagnification: 1.36,
  dockShowRunningApps: true,
  dockShowDynamicPill: true,
  autoHideWinTaskbar: false,
  targetFps: 0,
  hitTestHz: 0,
  uncapFps: false,
  animationSpeed: 1.0,
  reduceMotion: false,
  memoryMode: "ultra-low",
  fontFamily: "Segoe UI Variable Text",
  fontScale: 1.0,
  fontWeight: 500,
  fontSharpness: "crisp",
  showFpsOverlay: false,
  enabledTabs: ["media", "timer", "apps", "clipboard"],
  quickApps: [],
};

export function applyVisualThemeVars(config: AppConfig) {
  const root = document.documentElement;
  root.style.setProperty("--accent", config.accentColor);
  root.style.setProperty("--glass-alpha", String(config.glassOpacity));
  root.style.setProperty("--specular", String(config.specularIntensity));
  root.style.setProperty("--font-scale", String(config.fontScale || 1));
  root.style.setProperty("--font-weight-base", String(config.fontWeight || 500));
  root.style.setProperty("--anim-scale", String(Math.max(0.3, config.animationSpeed || 1)));
  const family = (config.fontFamily || "Segoe UI Variable Text").trim();
  root.style.setProperty(
    "--font-ui",
    `"${family}", "Segoe UI Variable Text", "Segoe UI Variable Display", "Segoe UI", system-ui, sans-serif`
  );
  root.dataset.fontSharpness = config.fontSharpness || "crisp";
  root.dataset.reduceMotion = config.reduceMotion ? "true" : "false";
}
