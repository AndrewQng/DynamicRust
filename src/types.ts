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
  blurStrength: number;
  glassOpacity: number;
  specularIntensity: number;
  refractionEnabled: boolean;
  liveBackdrop: boolean;
  backdropFps: number;
  accentColor: string;
  dockPosition: DockPosition;
  topOffset: number;
  horizontalOffset: number;
  scale: number;
  autoCollapseMs: number;
  clock24h: boolean;
  showClock: boolean;
  showBattery: boolean;
  showSysStats: boolean;
  showMediaInIdle: boolean;
  showVolumeHud: boolean;
  ambientGlow: boolean;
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

export interface HitRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export const DEFAULT_CONFIG: AppConfig = {
  glassPreset: "liquid",
  blurStrength: 18,
  glassOpacity: 0.34,
  specularIntensity: 0.82,
  refractionEnabled: true,
  liveBackdrop: true,
  backdropFps: 12,
  accentColor: "#38bdf8",
  dockPosition: "top-center",
  topOffset: 10,
  horizontalOffset: 0,
  scale: 1.0,
  autoCollapseMs: 4800,
  clock24h: true,
  showClock: true,
  showBattery: true,
  showSysStats: false,
  showMediaInIdle: true,
  showVolumeHud: true,
  ambientGlow: true,
  enabledTabs: ["media", "timer", "apps", "clipboard"],
  quickApps: [],
};
