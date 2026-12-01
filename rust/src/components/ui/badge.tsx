import type { ReactNode } from "react";

import { cn } from "@/lib/utils";

type BadgeVariant = "primary" | "muted" | "green";

const styles: Record<BadgeVariant, string> = {
  primary:
    "border-[#00FF66]/60 bg-[#00FF66]/[0.15] text-[#00FF66] shadow-[0_0_10px_rgba(0,255,102,0.15)]",
  muted: "border-white/10 bg-white/[0.04] text-neutral-400",
  green: "border-[#00FF66]/30 bg-[#00FF66]/10 text-[#00FF66]",
};

export function Badge({
  children,
  variant = "muted",
  className,
}: {
  children: ReactNode;
  variant?: BadgeVariant;
  className?: string;
}) {
  return (
    <span
      className={cn(
        "inline-flex items-center rounded-md border px-1.5 py-[2px] text-[9px] font-bold tracking-[0.08em]",
        styles[variant],
        className
      )}
    >
      {children}
    </span>
  );
}
