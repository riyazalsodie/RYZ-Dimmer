import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Loader2, TriangleAlert } from "lucide-react";

import { TitleBar } from "@/components/TitleBar";
import { DisplaysView } from "@/components/DisplaysView";
import { SettingsScreen } from "@/components/SettingsScreen";
import { Button } from "@/components/ui/button";
import { TooltipProvider } from "@/components/ui/tooltip";
import { clamp } from "@/lib/utils";
import type { Snapshot, ViewMode } from "@/types";

const WINDOW_HEIGHT = 465;

function widthForMonitors(count: number) {
  // Same sizing rule as the Qt dashboard: 18px margins + 2px border around
  // fixed 245px cards separated by 14px.
  const needed = count * 245 + Math.max(0, count - 1) * 14 + 38;
  return Math.max(542, Math.min(1100, needed));
}

export default function App() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [view, setView] = useState<ViewMode>("displays");
  const [refreshing, setRefreshing] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const lastWidth = useRef(542);

  const load = useCallback(async () => {
    try {
      const next = await invoke<Snapshot>("get_snapshot");
      setSnapshot(next);
      setError(null);
    } catch (err) {
      setError(String(err));
    }
  }, []);

  useEffect(() => {
    void load();
    const unlisten = listen<Snapshot>("state:update", (event) => {
      setSnapshot(event.payload);
    });
    return () => {
      void unlisten.then((stop) => stop());
    };
  }, [load]);

  const monitorCount = snapshot?.monitors.length ?? 0;
  useEffect(() => {
    const width = widthForMonitors(monitorCount);
    if (width !== lastWidth.current) {
      lastWidth.current = width;
      void invoke("resize_dashboard", { width, height: WINDOW_HEIGHT });
    }
  }, [monitorCount]);

  const patchConfig = useCallback((patch: Partial<Snapshot["config"]>) => {
    setSnapshot((prev) =>
      prev ? { ...prev, config: { ...prev.config, ...patch } } : prev
    );
  }, []);

  const setMonitorDim = useCallback((monitor: string, level: number) => {
    setSnapshot((prev) => {
      if (!prev) return prev;
      const monitors = { ...prev.config.monitors, [monitor]: level };
      const live = prev.monitors;
      const master = live.length
        ? Math.round(
            live.reduce((total, item) => total + (monitors[item.name] ?? 0), 0) /
              live.length
          )
        : prev.config.master_dimmer;
      return {
        ...prev,
        config: { ...prev.config, monitors, master_dimmer: master },
      };
    });
    void invoke("set_monitor_dim", { monitor, level });
  }, []);

  const setAllDims = useCallback((level: number) => {
    setSnapshot((prev) => {
      if (!prev) return prev;
      const monitors = { ...prev.config.monitors };
      for (const monitor of prev.monitors) monitors[monitor.name] = level;
      return {
        ...prev,
        config: { ...prev.config, master_dimmer: level, monitors },
      };
    });
    void invoke("set_all_dims", { level });
  }, []);

  const setFlag = useCallback((key: string, value: boolean) => {
    setSnapshot((prev) => {
      if (!prev) return prev;
      return {
        ...prev,
        config: { ...prev.config, [key]: value } as Snapshot["config"],
      };
    });
    void invoke("set_flag", { key, value });
  }, []);

  const setAutostart = useCallback((enabled: boolean) => {
    setSnapshot((prev) =>
      prev
        ? {
            ...prev,
            autostart: enabled,
            config: { ...prev.config, auto_start: enabled },
          }
        : prev
    );
    void invoke<boolean>("set_autostart", { enabled }).then((ok) => {
      if (ok) return;
      setSnapshot((prev) =>
        prev
          ? {
              ...prev,
              autostart: !enabled,
              config: { ...prev.config, auto_start: !enabled },
            }
          : prev
      );
    });
  }, []);

  const setMaxLimit = useCallback((value: number) => {
    const limit = clamp(Math.round(value), 50, 95);
    setSnapshot((prev) => {
      if (!prev) return prev;
      const monitors: Record<string, number> = {};
      for (const [name, dim] of Object.entries(prev.config.monitors)) {
        monitors[name] = Math.min(dim, limit);
      }
      return {
        ...prev,
        config: {
          ...prev.config,
          max_dim_limit: limit,
          master_dimmer: Math.min(prev.config.master_dimmer, limit),
          monitors,
        },
      };
    });
    void invoke("set_max_limit", { limit });
  }, []);

  const setColor = useCallback(
    (hex: string) => {
      patchConfig({ overlay_color: hex });
      void invoke("set_overlay_color", { color: hex });
    },
    [patchConfig]
  );

  const toggleTopmost = useCallback(() => {
    const enabled = !(snapshot?.config.always_on_top ?? true);
    patchConfig({ always_on_top: enabled });
    void invoke("set_always_on_top", { enabled });
  }, [patchConfig, snapshot?.config.always_on_top]);

  const refresh = useCallback(async () => {
    setRefreshing(true);
    try {
      setSnapshot(await invoke<Snapshot>("refresh_monitors"));
    } finally {
      setRefreshing(false);
    }
  }, []);

  const openUrl = useCallback((url: string) => {
    void invoke("open_url", { url });
  }, []);

  if (error) {
    return (
      <div className="flex h-screen w-screen items-center justify-center bg-black p-6">
        <div className="max-w-sm rounded-2xl border border-red-500/20 bg-red-500/5 p-6 text-center">
          <TriangleAlert className="mx-auto h-6 w-6 text-red-400" />
          <h1 className="mt-3 text-sm font-semibold text-white">Backend unavailable</h1>
          <p className="mt-1 break-words text-[11px] text-neutral-500">{error}</p>
          <Button className="mt-4" size="sm" onClick={() => void load()}>
            Retry
          </Button>
        </div>
      </div>
    );
  }

  if (!snapshot) {
    return (
      <div className="flex h-screen w-screen flex-col items-center justify-center gap-3 bg-black">
        <Loader2 className="h-6 w-6 animate-spin text-[#00FF66]" />
        <p className="font-nasalization text-[10px] tracking-[0.22em] text-neutral-500">
          RYZ DIMMER
        </p>
      </div>
    );
  }

  return (
    <TooltipProvider delayDuration={250}>
      <div className="h-screen w-screen overflow-hidden bg-transparent">
        <div className="app-surface relative flex h-full w-full flex-col overflow-hidden rounded-[20px] border border-[#1E2530]">
          <TitleBar
            alwaysOnTop={snapshot.config.always_on_top}
            settingsOpen={view === "settings"}
            onToggleTopmost={toggleTopmost}
            onToggleSettings={() =>
              setView((current) => (current === "settings" ? "displays" : "settings"))
            }
          />

          <main className="min-h-0 flex-1 overflow-hidden">
            {view === "displays" ? (
              <DisplaysView
                snapshot={snapshot}
                refreshing={refreshing}
                onRefresh={() => void refresh()}
                onDim={setMonitorDim}
                onAll={setAllDims}
              />
            ) : (
              <SettingsScreen
                snapshot={snapshot}
                onFlag={setFlag}
                onAutostart={setAutostart}
                onMaxLimit={setMaxLimit}
                onColor={setColor}
                onResetAll={() => setAllDims(0)}
                onOpenUrl={openUrl}
              />
            )}
          </main>
        </div>
      </div>
    </TooltipProvider>
  );
}
