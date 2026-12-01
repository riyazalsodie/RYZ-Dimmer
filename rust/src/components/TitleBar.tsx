import { invoke } from "@tauri-apps/api/core";
import { Minus, Pin, PinOff, Settings2, X } from "lucide-react";

import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";

interface TitleBarProps {
  alwaysOnTop: boolean;
  settingsOpen: boolean;
  onToggleTopmost: () => void;
  onToggleSettings: () => void;
}

const controlClass =
  "focus-ring flex h-[26px] w-[26px] items-center justify-center rounded-md text-neutral-400 transition-all duration-150 hover:bg-white/10 hover:text-white active:bg-white/20";

export function TitleBar({
  alwaysOnTop,
  settingsOpen,
  onToggleTopmost,
  onToggleSettings,
}: TitleBarProps) {
  return (
    <header
      data-tauri-drag-region
      className="relative z-20 flex h-12 shrink-0 select-none items-center justify-between gap-2 rounded-t-[20px] border-b border-[#181E26] bg-black px-2.5"
    >
      <div
        data-tauri-drag-region
        className="flex h-full flex-1 cursor-move items-center gap-2 px-1"
      >
        <img
          src="/logo.png"
          alt="RYZ"
          draggable={false}
          className="h-5 w-5 object-contain drop-shadow-[0_0_7px_rgba(0,255,102,0.5)]"
        />
        <span className="font-nasalization flex items-center gap-1.5 text-[11px] tracking-[0.14em] text-[#00FF66]">
          RYZ DIMMER
          <span className="inline-block h-1.5 w-1.5 rounded-full bg-[#00FF66] shadow-[0_0_6px_#00FF66]" />
        </span>
      </div>

      <div className="flex items-center gap-0.5">
        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              onClick={onToggleTopmost}
              aria-pressed={alwaysOnTop}
              className={cn(
                controlClass,
                alwaysOnTop &&
                  "bg-[#00FF66]/10 text-[#00FF66] hover:bg-[#00FF66]/[0.15] hover:text-[#00FF66]"
              )}
            >
              {alwaysOnTop ? (
                <Pin className="h-3 w-3 fill-current" />
              ) : (
                <PinOff className="h-3 w-3" />
              )}
            </button>
          </TooltipTrigger>
          <TooltipContent>Always on Top {alwaysOnTop ? "enabled" : "disabled"}</TooltipContent>
        </Tooltip>

        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              onClick={onToggleSettings}
              aria-pressed={settingsOpen}
              className={cn(
                controlClass,
                settingsOpen && "bg-[#00FF66]/10 text-[#00FF66] hover:text-[#00FF66]"
              )}
            >
              <Settings2
                className={cn(
                  "h-3.5 w-3.5 transition-transform duration-300 ease-out",
                  settingsOpen && "rotate-180"
                )}
              />
            </button>
          </TooltipTrigger>
          <TooltipContent>{settingsOpen ? "Back to displays" : "Settings"}</TooltipContent>
        </Tooltip>

        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              onClick={() => void invoke("minimize_window")}
              className={controlClass}
            >
              <Minus className="h-3.5 w-3.5" />
            </button>
          </TooltipTrigger>
          <TooltipContent>Minimize</TooltipContent>
        </Tooltip>

        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              onClick={() => void invoke("close_window")}
              className={cn(controlClass, "hover:bg-red-600 hover:text-white active:bg-red-700")}
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </TooltipTrigger>
          <TooltipContent>Close</TooltipContent>
        </Tooltip>
      </div>
    </header>
  );
}
