import React, { useEffect, useRef } from "react";
import { GlassPreset } from "../types";

export const BACKDROP_W = 224;
export const BACKDROP_H = 216;

interface LiquidSurfaceProps {
  preset: GlassPreset;
  liveBackdrop: boolean;
  refractionEnabled: boolean;
  ambientImage?: string | null;
  ambientGlow?: boolean;
  scale?: number;
  className?: string;
  style?: React.CSSProperties;
  backdropCanvasSource: HTMLCanvasElement | null;
  backdropTick: number;
  containerRef?: React.RefObject<HTMLDivElement>;
  onMouseEnter?: React.MouseEventHandler<HTMLDivElement>;
  onMouseLeave?: React.MouseEventHandler<HTMLDivElement>;
  onWheel?: React.WheelEventHandler<HTMLDivElement>;
  onClick?: React.MouseEventHandler<HTMLDivElement>;
  children: React.ReactNode;
}

export const LiquidSurface: React.FC<LiquidSurfaceProps> = ({
  preset,
  liveBackdrop,
  refractionEnabled,
  ambientImage,
  ambientGlow = false,
  scale = 1,
  className = "",
  style,
  backdropCanvasSource,
  backdropTick,
  containerRef,
  onMouseEnter,
  onMouseLeave,
  onWheel,
  onClick,
  children,
}) => {
  const internalRef = useRef<HTMLDivElement>(null);
  const surfaceRef = containerRef ?? internalRef;
  const localCanvasRef = useRef<HTMLCanvasElement>(null);

  // Keep the local clipped backdrop canvas pixel-aligned with the window coordinates
  useEffect(() => {
    if (!liveBackdrop || !backdropCanvasSource) return;
    const canvas = localCanvasRef.current;
    const el = surfaceRef.current;
    if (!canvas || !el) return;

    const rect = el.getBoundingClientRect();
    const inv = 1 / Math.max(scale, 0.5);
    canvas.style.transform = `translate3d(${(-rect.left * inv).toFixed(2)}px, ${(-rect.top * inv).toFixed(2)}px, 0) scale(${inv.toFixed(4)})`;

    const ctx = canvas.getContext("2d");
    if (ctx) {
      ctx.drawImage(backdropCanvasSource, 0, 0, BACKDROP_W, BACKDROP_H);
    }
  }, [liveBackdrop, backdropCanvasSource, backdropTick, surfaceRef, scale]);

  const handleMouseMove: React.MouseEventHandler<HTMLDivElement> = (e) => {
    const el = surfaceRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const mx = ((e.clientX - rect.left) / Math.max(rect.width, 1)) * 100;
    const my = ((e.clientY - rect.top) / Math.max(rect.height, 1)) * 100;
    el.style.setProperty("--mx", `${mx.toFixed(1)}%`);
    el.style.setProperty("--my", `${my.toFixed(1)}%`);
  };

  return (
    <div
      ref={surfaceRef}
      className={`glass-surface ${className}`}
      data-preset={preset}
      style={style}
      onMouseMove={handleMouseMove}
      onMouseEnter={onMouseEnter}
      onMouseLeave={onMouseLeave}
      onWheel={onWheel}
      onClick={onClick}
    >
      {liveBackdrop && (
        <div className="backdrop-clip">
          <canvas
            ref={localCanvasRef}
            width={BACKDROP_W}
            height={BACKDROP_H}
            className={`backdrop-canvas ${refractionEnabled ? "backdrop-refract" : ""}`}
          />
        </div>
      )}

      {ambientGlow && ambientImage && (
        <div
          className="glass-ambient"
          style={{ backgroundImage: `url(${ambientImage})` }}
        />
      )}

      <div className="glass-sheen" />
      <div className="glass-rim" />
      <div className="glass-content">{children}</div>
    </div>
  );
};
