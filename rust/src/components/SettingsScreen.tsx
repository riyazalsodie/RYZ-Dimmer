import { Palette, RotateCcw, ShieldCheck } from "lucide-react";

import { Switch } from "@/components/ui/switch";
import { NeonSlider } from "@/components/NeonSlider";
import { Credits } from "@/components/Credits";
import { cn } from "@/lib/utils";
import { TINTS, type Snapshot } from "@/types";

interface SettingsScreenProps {
  snapshot: Snapshot;
  onFlag: (key: string, value: boolean) => void;
  onAutostart: (value: boolean) => void;
  onMaxLimit: (value: number) => void;
  onColor: (hex: string) => void;
  onResetAll: () => void;
  onOpenUrl: (url: string) => void;
}

function SettingRow({
  label,
  checked,
  onChange,
}: {
  label: string;
  checked: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <div className="flex items-center justify-between gap-3 py-[8px]">
      <span className="min-w-0 text-[11px] font-semibold leading-snug text-white">
        {label}
      </span>
      <Switch checked={checked} onCheckedChange={onChange} />
    </div>
  );
}

export function SettingsScreen({
  snapshot,
  onFlag,
  onAutostart,
  onMaxLimit,
  onColor,
  onResetAll,
  onOpenUrl,
}: SettingsScreenProps) {
  const { config, autostart, version } = snapshot;
  const cap = config.max_dim_limit;

  return (
    <div className="animate-page-in flex h-full min-h-0 flex-col px-4 pb-1.5 pt-3.5">
      <div className="shrink-0">
        <h2 className="text-[17px] font-bold leading-tight text-white">
          Application Settings
        </h2>
        <p className="text-[9.5px] text-neutral-500">
          Startup, tray behaviour and dimming safety.
        </p>
      </div>

      <div className="mt-2.5 shrink-0 rounded-[18px] border border-[#1E2530] bg-[#050505] px-3.5 py-1">
        <div className="divide-y divide-white/5">
          <SettingRow
            label="Run RYZ Dimmer automatically when Windows starts"
            checked={autostart}
            onChange={onAutostart}
          />
          <SettingRow
            label="Minimize to system tray when closing window"
            checked={config.minimize_to_tray}
            onChange={(value) => onFlag("minimize_to_tray", value)}
          />
          <SettingRow
            label="Minimize to tray on startup"
            checked={config.start_minimized}
            onChange={(value) => onFlag("start_minimized", value)}
          />
          <SettingRow
            label="Keep the dashboard always on top"
            checked={config.always_on_top}
            onChange={(value) => onFlag("always_on_top", value)}
          />
        </div>

        <div className="h-px bg-white/5" />

        <div className="py-2">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-1.5">
              <ShieldCheck className="h-3 w-3 text-[#00FF66]" />
              <span className="text-[11px] font-semibold text-white">
                Maximum dimming safety cap
              </span>
            </div>
            <span className="text-[11px] font-extrabold tabular-nums text-[#00FF66]">
              {cap}%
            </span>
          </div>
          <NeonSlider
            className="mt-0.5"
            value={cap}
            min={50}
            max={95}
            onChange={onMaxLimit}
            ariaLabel="Maximum dimming safety cap"
          />
        </div>

        <div className="h-px bg-white/5" />

        <div className="py-2">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-1.5">
              <Palette className="h-3 w-3 text-[#00FF66]" />
              <span className="text-[10px] font-bold tracking-[0.12em] text-neutral-300">
                OVERLAY TINT
              </span>
            </div>
            <button
              type="button"
              onClick={onResetAll}
              title="Reset every display to 0%"
              className="focus-ring flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[9px] font-semibold text-neutral-500 transition-colors hover:bg-white/5 hover:text-[#00FF66]"
            >
              <RotateCcw className="h-2.5 w-2.5" />
              Reset
            </button>
          </div>

          <div className="mt-1.5 grid grid-cols-4 gap-1.5">
            {TINTS.map((tint) => {
              const selected =
                config.overlay_color.toUpperCase() === tint.hex.toUpperCase();
              return (
                <button
                  key={tint.hex}
                  type="button"
                  onClick={() => onColor(tint.hex)}
                  title={`${tint.name} · ${tint.note}`}
                  className={cn(
                    "focus-ring flex h-[38px] flex-col items-center justify-center gap-[3px] rounded-lg border transition-all duration-150",
                    selected
                      ? "border-[#00FF66]/60 bg-[#00FF66]/10"
                      : "border-white/[0.08] bg-white/[0.02] hover:border-white/20"
                  )}
                >
                  <span
                    className="h-3 w-3 rounded-full border border-white/25"
                    style={{ backgroundColor: tint.hex }}
                  />
                  <span
                    className={cn(
                      "text-[7px] font-bold tracking-[0.08em]",
                      selected ? "text-[#00FF66]" : "text-neutral-500"
                    )}
                  >
                    {tint.name.split(" ").pop()?.toUpperCase()}
                  </span>
                </button>
              );
            })}
          </div>
        </div>
      </div>

      <div className="min-h-0 flex-1" />

      <Credits version={version} onOpenUrl={onOpenUrl} />
    </div>
  );
}
