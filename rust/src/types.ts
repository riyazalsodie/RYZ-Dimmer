export interface MonitorInfo {
  index: number;
  name: string;
  model_name: string;
  width: number;
  height: number;
  x: number;
  y: number;
  refresh_rate: number;
  is_primary: boolean;
  aliases: string[];
}

export interface DimmerConfig {
  monitors: Record<string, number>;
  master_dimmer: number;
  auto_start: boolean;
  minimize_to_tray: boolean;
  start_minimized: boolean;
  always_on_top: boolean;
  window_x: number | null;
  window_y: number | null;
  max_dim_limit: number;
  overlay_color: string;
}

export interface Snapshot {
  config: DimmerConfig;
  monitors: MonitorInfo[];
  autostart: boolean;
  version: string;
}

export type ViewMode = "displays" | "settings";

export interface Tint {
  hex: string;
  name: string;
  note: string;
}

export const TINTS: Tint[] = [
  { hex: "#000000", name: "OLED Black", note: "Pitch black" },
  { hex: "#1C1000", name: "Warm Amber", note: "Eye care" },
  { hex: "#1C0505", name: "Night Red", note: "Low blue light" },
  { hex: "#000B1C", name: "Deep Blue", note: "Cool night" },
];
