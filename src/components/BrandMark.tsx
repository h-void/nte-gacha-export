import appIconUrl from "@/assets/app-icon.png";

interface BrandMarkProps {
  size?: "sm" | "lg";
}

export function BrandMark({ size = "sm" }: BrandMarkProps) {
  const dimension =
    size === "lg" ? "h-14 w-14 rounded-2xl shadow-lg" : "h-9 w-9 rounded-xl shadow-xs";

  return (
    <div
      className={`relative shrink-0 overflow-hidden ring-1 ring-amber-400/40 ${dimension}`}
      aria-hidden="true"
    >
      <img
        src={appIconUrl}
        alt=""
        className="h-full w-full object-cover select-none"
        draggable={false}
      />
    </div>
  );
}
