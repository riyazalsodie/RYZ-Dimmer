interface CreditsProps {
  version: string;
  onOpenUrl: (url: string) => void;
}

export function Credits({ version, onOpenUrl }: CreditsProps) {
  return (
    <div className="flex shrink-0 items-center justify-center gap-1.5 py-1 text-[8.5px]">
      <span className="tracking-[0.14em] text-neutral-600">DEVELOPED BY</span>
      <button
        type="button"
        onClick={() => onOpenUrl("https://riyazz.dev")}
        className="focus-ring text-shimmer font-nasalization text-[9px] tracking-[0.16em]"
        title="Open riyazz.dev"
      >
        R ! Y 4 Z
      </button>
      <span className="text-neutral-800">·</span>
      <button
        type="button"
        onClick={() => onOpenUrl("https://github.com/riyazalsodie/RYZ-Dimmer")}
        className="text-neutral-600 transition-colors hover:text-neutral-300"
      >
        GitHub
      </button>
      <span className="text-neutral-800">·</span>
      <span className="text-neutral-700">v{version}</span>
    </div>
  );
}
