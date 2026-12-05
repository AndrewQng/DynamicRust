export type GlassPreset = "liquid" | "frosted" | "smoked" | "crystal";
export type DockPosition = "top-center" | "top-left" | "top-right";
export type IslandTabId = "media" | "timer" | "apps" | "clipboard";

export interface QuickApp {
  id: string;
  name: string;
  target: string;
  icon: string;
  color: string;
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
  hoverOpenDelayMs: 220,
  autoCollapseMs: 1100,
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
  dockIconSize: 44,
  dockMagnification: 1.34,
  dockShowRunningApps: true,
  dockShowDynamicPill: true,
  autoHideWinTaskbar: false,
  enabledTabs: ["media", "timer", "apps", "clipboard"],
  quickApps: [],
};
