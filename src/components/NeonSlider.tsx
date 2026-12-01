import { useCallback, useEffect, useRef, useState } from "react";

import { cn, clamp } from "@/lib/utils";

interface NeonSliderProps {
  value: number;
  min?: number;
  max?: number;
  step?: number;
  onChange: (value: number) => void;
  onDraggingChange?: (dragging: boolean) => void;
  disabled?: boolean;
  className?: string;
  ariaLabel?: string;
}

/**
 * Custom-painted slider with the original's neon thumb: a 4px track, a glowing
 * green fill, and a handle that swells with a halo on hover and drag.
 */
export function NeonSlider({
  value,
  min = 0,
  max = 100,
  step = 1,
  onChange,
  onDraggingChange,
  disabled = false,
  className,
  ariaLabel,
}: NeonSliderProps) {
  const trackRef = useRef<HTMLDivElement>(null);
  const draggingRef = useRef(false);
  const lastSentRef = useRef(value);
  const [hovered, setHovered] = useState(false);
  const [dragging, setDragging] = useState(false);

  useEffect(() => {
    if (!draggingRef.current) lastSentRef.current = value;
  }, [value]);

  const percent = max > min ? clamp(((value - min) / (max - min)) * 100, 0, 100) : 0;

  const commit = useCallback(
    (clientX: number) => {
      const track = trackRef.current;
      if (!track || max <= min) return;
      const rect = track.getBoundingClientRect();
      if (rect.width <= 0) return;
      const ratio = clamp((clientX - rect.left) / rect.width, 0, 1);
      const raw = min + ratio * (max - min);
      const snapped = clamp(Math.round(raw / step) * step, min, max);
      if (snapped === lastSentRef.current) return;
      lastSentRef.current = snapped;
      onChange(snapped);
    },
    [max, min, onChange, step]
  );

  const beginDrag = (event: React.PointerEvent<HTMLDivElement>) => {
    if (disabled) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    draggingRef.current = true;
    setDragging(true);
    onDraggingChange?.(true);
    commit(event.clientX);
  };

  const moveDrag = (event: React.PointerEvent<HTMLDivElement>) => {
    if (!draggingRef.current || disabled) return;
    commit(event.clientX);
  };

  const endDrag = (event: React.PointerEvent<HTMLDivElement>) => {
    if (!draggingRef.current) return;
    draggingRef.current = false;
    setDragging(false);
    onDraggingChange?.(false);
    try {
      event.currentTarget.releasePointerCapture(event.pointerId);
    } catch {
      /* pointer already released */
    }
  };

  const onKeyDown = (event: React.KeyboardEvent<HTMLDivElement>) => {
    if (disabled) return;
    const page = Math.max(step, Math.round((max - min) / 10));
    let next = value;
    switch (event.key) {
      case "ArrowLeft":
      case "ArrowDown":
        next -= step;
        break;
      case "ArrowRight":
      case "ArrowUp":
        next += step;
        break;
      case "PageDown":
        next -= page;
        break;
      case "PageUp":
        next += page;
        break;
      case "Home":
        next = min;
        break;
      case "End":
        next = max;
        break;
      default:
        return;
    }
    event.preventDefault();
    onChange(clamp(next, min, max));
  };

  const raised = dragging || hovered;
  const thumbSize = dragging ? 15 : hovered ? 13 : 10;
  const halo = dragging ? 6 : hovered ? 4 : 0;

  return (
    <div
      role="slider"
      tabIndex={disabled ? -1 : 0}
      aria-label={ariaLabel}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={value}
      aria-disabled={disabled}
      onPointerDown={beginDrag}
      onPointerMove={moveDrag}
      onPointerUp={endDrag}
      onPointerCancel={endDrag}
      onPointerEnter={() => setHovered(true)}
      onPointerLeave={() => setHovered(false)}
      onKeyDown={onKeyDown}
      className={cn(
        "focus-ring relative flex h-[26px] touch-none select-none items-center rounded-md px-[7px]",
        disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer",
        className
      )}
    >
      <div ref={trackRef} className="relative h-[4px] w-full rounded-full bg-[#161D26]">
        <div
          className="absolute inset-y-0 left-0 rounded-full bg-[#00FF66] transition-[width] duration-75"
          style={{
            width: `${percent}%`,
            boxShadow: raised ? "0 0 12px rgba(0,255,102,0.55)" : "0 0 8px rgba(0,255,102,0.3)",
          }}
        />
        <div
          className="absolute top-1/2 -translate-x-1/2 -translate-y-1/2 rounded-full border-[1.5px] border-black bg-[#00FF66]"
          style={{
            left: `${percent}%`,
            width: thumbSize,
            height: thumbSize,
            boxShadow: `0 0 0 ${halo}px rgba(0,255,102,0.22), 0 0 12px rgba(0,255,102,${
              raised ? 0.55 : 0.3
            })`,
            transition: "width 120ms ease-out, height 120ms ease-out, box-shadow 120ms ease-out",
          }}
        />
      </div>
    </div>
  );
}
