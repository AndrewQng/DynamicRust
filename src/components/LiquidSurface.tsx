import React from "react";
import { GlassPreset } from "../types";

interface LiquidSurfaceProps {
  preset: GlassPreset;
  ambientImage?: string | null;
  ambientGlow?: boolean;
  className?: string;
  style?: React.CSSProperties;
  containerRef?: React.RefObject<HTMLDivElement>;
  onMouseEnter?: React.MouseEventHandler<HTMLDivElement>;
  onMouseLeave?: React.MouseEventHandler<HTMLDivElement>;
  onWheel?: React.WheelEventHandler<HTMLDivElement>;
  onClick?: React.MouseEventHandler<HTMLDivElement>;
  children: React.ReactNode;
}

/**
 * Zero-overhead GPU Liquid Glass surface (memoized, no permanent layer promotion on text).
 */
export const LiquidSurface: React.FC<LiquidSurfaceProps> = React.memo(
  ({
    preset,
    ambientImage,
    ambientGlow = false,
    className = "",
    style,
    containerRef,
    onMouseEnter,
    onMouseLeave,
    onWheel,
    onClick,
    children,
  }) => {
    return (
      <div
        ref={containerRef}
        className={`glass-surface ${className}`}
        data-preset={preset}
        style={style}
        onMouseEnter={onMouseEnter}
        onMouseLeave={onMouseLeave}
        onWheel={onWheel}
        onClick={onClick}
      >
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
  }
);
