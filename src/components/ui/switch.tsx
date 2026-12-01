import * as React from "react";
import * as SwitchPrimitive from "@radix-ui/react-switch";

import { cn } from "@/lib/utils";

const Switch = React.forwardRef<
  React.ElementRef<typeof SwitchPrimitive.Root>,
  React.ComponentPropsWithoutRef<typeof SwitchPrimitive.Root>
>(({ className, ...props }, ref) => (
  <SwitchPrimitive.Root
    ref={ref}
    className={cn(
      "focus-ring group relative inline-flex h-[22px] w-[40px] shrink-0 cursor-pointer items-center rounded-full border transition-colors duration-200",
      "data-[state=checked]:border-[#00FF66]/60 data-[state=checked]:bg-[#00FF66]/20",
      "data-[state=unchecked]:border-white/10 data-[state=unchecked]:bg-white/[0.04]",
      "disabled:cursor-not-allowed disabled:opacity-50",
      className
    )}
    {...props}
  >
    <SwitchPrimitive.Thumb
      className={cn(
        "pointer-events-none block h-4 w-4 rounded-full transition-all duration-200",
        "data-[state=checked]:translate-x-[20px] data-[state=checked]:bg-[#00FF66] data-[state=checked]:shadow-[0_0_10px_rgba(0,255,102,0.75)]",
        "data-[state=unchecked]:translate-x-[3px] data-[state=unchecked]:bg-neutral-500"
      )}
    />
  </SwitchPrimitive.Root>
));
Switch.displayName = "Switch";

export { Switch };
