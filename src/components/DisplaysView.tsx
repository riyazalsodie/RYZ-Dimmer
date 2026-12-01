import { RefreshCw } from "lucide-react";

import { MonitorCard } from "@/components/MonitorCard";
import { NeonSlider } from "@/components/NeonSlider";
import { cn } from "@/lib/utils";
import type { Snapshot } from "@/types";

interface DisplaysViewProps {
  snapshot: Snapshot;
  refreshing: boolean;
  onRefresh: () => void;
  onDim: (monitor: string, level: number) => void;
  onAll: (level: number) => void;
}

export function DisplaysView({
  snapshot,
  refreshing,
  onRefresh,
  onDim,
  onAll,
}: DisplaysViewProps) {
  const { config, monitors } = snapshot;
  const maxLimit = config.max_dim_limit;
  const master = Math.min(config.master_dimmer, maxLimit);

  return (
    <div className="animate-page-in flex h-full min-h-0 flex-col px-4 pb-3 pt-3">
      <div className="flex shrink-0 items-center justify-between">
        <div className="flex items-center gap-2">
          <h2 className="text-[11.5px] font-extrabold tracking-wide text-white">
            Connected Monitors
          </h2>
          <span className="rounded-md border border-[#00FF66]/30 bg-[#00FF66]/10 px-1.5 py-[1px] text-[8px] font-bold text-[#00FF66]">
            {monitors.length}
          </span>
        </div>
        <button
          type="button"
          onClick={onRefresh}
          title="Rescan displays"
          className="focus-ring flex h-6 w-6 items-center justify-center rounded-md text-neutral-500 transition-colors hover:bg-white/5 hover:text-[#00FF66]"
        >
          <RefreshCw className={cn("h-3 w-3", refreshing && "animate-spin")} />
        </button>
      </div>

      {monitors.length === 0 ? (
        <div className="mt-2 flex flex-1 flex-col items-center justify-center rounded-[18px] border border-dashed border-white/10 bg-white/[0.01] p-6 text-center">
          <p className="text-[11px] font-semibold text-neutral-300">No displays detected</p>
          <p className="mt-1 text-[9.5px] text-neutral-500">
            Connect a monitor and rescan.
          </p>
          <button
            type="button"
            onClick={onRefresh}
            className="focus-ring mt-3 rounded-lg bg-[#00FF66] px-3 py-1.5 text-[10px] font-bold text-black hover:bg-[#00E65C]"
          >
            Scan displays
          </button>
        </div>
      ) : (
        <div className="mt-2 flex-1 overflow-x-auto overflow-y-hidden">
          <div className="flex h-full items-start gap-3.5">
            {monitors.map((monitor) => (
              <MonitorCard
                key={monitor.name}
                monitor={monitor}
                dim={config.monitors[monitor.name] ?? 0}
                maxLimit={maxLimit}
                tint={config.overlay_color}
                onDim={onDim}
              />
            ))}
          </div>
        </div>
      )}

      <div className="mt-2 flex h-11 shrink-0 items-center gap-2.5 rounded-2xl border border-[#1E2530] bg-[#050505] px-3.5">
        <span className="shrink-0 text-[10.5px] font-extrabold text-[#00FF66]">
          Master Control:
        </span>
        <span className="w-8 shrink-0 text-[11px] font-extrabold tabular-nums text-[#00FF66]">
          {master}%
        </span>
        <NeonSlider
          className="min-w-0 flex-1"
          value={master}
          min={0}
          max={maxLimit}
          onChange={onAll}
          ariaLabel="Master dim level for all displays"
        />
      </div>
    </div>
  );
}
