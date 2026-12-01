import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Monitor as MonitorIcon } from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { NeonSlider } from "@/components/NeonSlider";
import { cn, hexToRgb } from "@/lib/utils";
import type { MonitorInfo } from "@/types";

interface MonitorCardProps {
  monitor: MonitorInfo;
  dim: number;
  maxLimit: number;
  tint: string;
  onDim: (monitor: string, level: number) => void;
}

function MonitorPreview({
  dim,
  tint,
  src,
}: {
  dim: number;
  tint: string;
  src: string | null;
}) {
  const alpha = Math.min(0.92, (dim / 100) * 0.92);

  return (
    <div className="relative mx-auto h-[80px] w-[160px] overflow-hidden rounded-lg border border-[#1C232E] bg-[#0A0F16]">
      <div className="absolute inset-0 bg-gradient-to-br from-[#12202E] via-[#0A1018] to-[#04070B]" />
      <div
        className="absolute inset-0 opacity-70"
        style={{
          backgroundImage:
            "radial-gradient(circle at 22% 12%, rgba(0,255,102,0.22), transparent 52%), radial-gradient(circle at 82% 90%, rgba(0,140,255,0.16), transparent 55%)",
        }}
      />
      <div className="absolute left-2.5 top-2.5 h-4 w-11 rounded-[2px] bg-[#00FF66]/85 shadow-[0_0_12px_rgba(0,255,102,0.45)]" />
      <div className="absolute right-2.5 top-2 h-7 w-16 rounded-[2px] border border-white/10 bg-white/[0.06]" />
      <div className="absolute left-2.5 top-[38px] h-[3px] w-12 rounded-full bg-white/15" />
      <div className="absolute left-2.5 top-[45px] h-[3px] w-8 rounded-full bg-white/10" />
      <div className="absolute inset-x-0 bottom-0 h-[6px] bg-black/70" />
      <div className="absolute bottom-[1.5px] left-2 h-[2px] w-5 rounded-full bg-[#00FF66]/50" />
      {src && (
        <img
          src={src}
          alt=""
          draggable={false}
          className="absolute inset-0 h-full w-full object-cover"
        />
      )}
      <div
        className="absolute inset-0 transition-colors duration-150"
        style={{ backgroundColor: `rgba(${hexToRgb(tint)}, ${alpha})` }}
      />
      <div
        className={cn(
          "absolute inset-0 rounded-lg ring-1 ring-inset transition-colors duration-150",
          dim > 0 ? "ring-[#00FF66]/45" : "ring-transparent"
        )}
      />
      <span className="absolute bottom-1.5 right-1.5 text-[6px] font-bold tracking-[0.16em] text-white/20">
        {src ? "LIVE" : "PREVIEW"}
      </span>
    </div>
  );
}

export function MonitorCard({
  monitor,
  dim,
  maxLimit,
  tint,
  onDim,
}: MonitorCardProps) {
  const active = dim > 0;
  const presets = Array.from(new Set([0, 25, 50, 75, maxLimit]))
    .filter((preset) => preset <= maxLimit)
    .sort((a, b) => a - b);

  const [preview, setPreview] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;

    const grab = async () => {
      if (document.hidden) return;
      try {
        const data = await invoke<string | null>("capture_monitor", {
          monitor: monitor.name,
        });
        if (!cancelled && data) setPreview(data);
      } catch {
        // Keep the last frame (or the fallback wallpaper) on failure.
      }
    };

    const initial = window.setTimeout(() => void grab(), 200);
    const timer = window.setInterval(() => void grab(), 4000);

    return () => {
      cancelled = true;
      window.clearTimeout(initial);
      window.clearInterval(timer);
    };
  }, [monitor.name]);

  return (
    <article
      className={cn(
        "flex h-[250px] w-[245px] shrink-0 flex-col rounded-[18px] border border-[#1E2530] bg-[#050505] p-3 transition-colors duration-200",
        "hover:border-[#00FF66]/60"
      )}
    >
      <div className="flex items-center justify-between gap-2">
        <span className="text-[13px] font-extrabold tracking-tight text-white">
          Display {monitor.index}
        </span>
        <div className="flex items-center gap-1.5">
          {monitor.is_primary ? (
            <Badge variant="primary">PRIMARY</Badge>
          ) : (
            <Badge variant="muted">DISPLAY</Badge>
          )}
          <MonitorIcon
            className={cn(
              "h-3 w-3 transition-colors",
              active ? "text-[#00FF66]" : "text-neutral-600"
            )}
          />
        </div>
      </div>

      <p
        className="mt-[3px] truncate text-[10.5px] font-semibold text-[#00FF66]"
        title={monitor.model_name}
      >
        {monitor.model_name}
      </p>
      <p className="truncate text-[9px] font-medium text-neutral-500">
        {monitor.width} × {monitor.height} @ {monitor.refresh_rate}Hz
        <span className="mx-1 text-neutral-700">·</span>
        ({monitor.x}, {monitor.y})
      </p>

      <div className="mt-2.5">
        <MonitorPreview dim={dim} tint={tint} src={preview} />
      </div>

      <div className="mt-auto flex items-end justify-between">
        <div className="flex items-baseline gap-0.5">
          <span
            className={cn(
              "text-[26px] font-extrabold leading-none tabular-nums transition-colors",
              active ? "text-[#00FF66]" : "text-neutral-500"
            )}
          >
            {dim}
          </span>
          <span className="text-[10px] font-bold text-neutral-500">%</span>
        </div>
        <span
          className={cn(
            "pb-0.5 text-[7.5px] font-bold tracking-[0.18em]",
            active ? "text-[#00FF66]/70" : "text-neutral-600"
          )}
        >
          {active ? "DIMMED" : "FULL BRIGHT"}
        </span>
      </div>

      <NeonSlider
        className="mt-0.5"
        value={dim}
        min={0}
        max={maxLimit}
        onChange={(value) => onDim(monitor.name, value)}
        ariaLabel={`Dim level for display ${monitor.index}`}
      />

      <div className="mt-1.5 flex gap-1">
        {presets.map((preset) => {
          const selected = dim === preset;
          return (
            <button
              key={preset}
              type="button"
              onClick={() => onDim(monitor.name, preset)}
              className={cn(
                "focus-ring h-[17px] flex-1 rounded-[4px] border text-[7.5px] font-bold transition-colors duration-150",
                selected
                  ? "border-[#00FF66] bg-[#00FF66] text-black"
                  : "border-[#1C232E] bg-[#0A0D12] text-neutral-500 hover:border-[#00FF66]/40 hover:text-[#00FF66]"
              )}
            >
              {preset === 0 ? "OFF" : preset === maxLimit && preset !== 75 ? "MAX" : `${preset}%`}
            </button>
          );
        })}
      </div>
    </article>
  );
}
