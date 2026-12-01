import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import { NeonSlider } from "@/components/NeonSlider";
import type { Snapshot } from "@/types";

function MenuItem({
  icon,
  label,
  trailing,
  onClick,
}: {
  icon: string;
  label: string;
  trailing?: string;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="focus-ring flex h-[30px] w-full items-center gap-2 rounded-md px-2.5 text-left text-[11px] font-semibold text-white transition-colors duration-100 hover:bg-[#00FF66] hover:font-extrabold hover:text-black"
    >
      <span className="w-[18px] shrink-0 text-center text-[11px]">{icon}</span>
      <span className="flex-1 truncate">{label}</span>
      {trailing ? <span className="text-[10px] font-bold">{trailing}</span> : null}
    </button>
  );
}

/**
 * Custom tray context menu, matching the original Qt menu: pitch black panel,
 * green hover, and a live dim slider embedded directly in the menu.
 */
export function TrayMenu() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);

  useEffect(() => {
    document.title = "RYZ Dimmer Menu";

    void invoke<Snapshot>("get_snapshot").then(setSnapshot);
    const unlisten = listen<Snapshot>("state:update", (event) =>
      setSnapshot(event.payload)
    );

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") void invoke("hide_tray_menu");
    };
    window.addEventListener("keydown", onKeyDown);

    return () => {
      void unlisten.then((stop) => stop());
      window.removeEventListener("keydown", onKeyDown);
    };
  }, []);

  if (!snapshot) {
    return <div className="h-screen w-screen bg-transparent" />;
  }

  const { config } = snapshot;
  const master = Math.min(config.master_dimmer, config.max_dim_limit);
  const close = () => void invoke("hide_tray_menu");

  const setAll = (level: number) => {
    setSnapshot((previous) => {
      if (!previous) return previous;
      const monitors: Record<string, number> = {};
      for (const monitor of previous.monitors) monitors[monitor.name] = level;
      return {
        ...previous,
        config: { ...previous.config, master_dimmer: level, monitors },
      };
    });
    void invoke("set_all_dims_broadcast", { level });
  };

  const choose = (command: string, args?: Record<string, unknown>) => {
    void invoke(command, args);
    close();
  };

  return (
    <div
      className="flex h-screen w-screen select-none items-center justify-center bg-transparent p-1.5"
      onContextMenu={(event) => event.preventDefault()}
    >
      <div className="w-full rounded-xl border border-[#1C232E] bg-black p-1.5 shadow-[0_14px_36px_rgba(0,0,0,0.85)]">
        <div className="flex h-7 items-center gap-2 px-2.5 text-[11px] font-extrabold tracking-wide text-[#00FF66]">
          <span>⚡</span>
          RYZ DIMMER
        </div>
        <div className="my-1 h-px bg-[#1A202A]" />

        <MenuItem
          icon="🎛"
          label="Open Dashboard"
          onClick={() => choose("show_dashboard")}
        />
        <MenuItem
          icon="🗕"
          label="Minimize to Tray"
          onClick={() => choose("hide_window")}
        />
        <MenuItem
          icon="📌"
          label="Always on Top"
          trailing={config.always_on_top ? "✓" : undefined}
          onClick={() =>
            choose("set_always_on_top", { enabled: !config.always_on_top })
          }
        />

        <div className="flex h-[40px] items-center gap-2 px-2">
          <span className="font-nasalization w-[58px] shrink-0 text-[9px] font-bold text-[#00FF66]">
            Dim: {master}%
          </span>
          <NeonSlider
            className="min-w-0 flex-1"
            value={master}
            min={0}
            max={config.max_dim_limit}
            onChange={setAll}
            ariaLabel="Master dim level"
          />
        </div>

        <div className="my-1 h-px bg-[#1A202A]" />

        <MenuItem
          icon="✕"
          label="Exit RYZ Dimmer"
          onClick={() => void invoke("quit_app")}
        />
      </div>
    </div>
  );
}

export default TrayMenu;
