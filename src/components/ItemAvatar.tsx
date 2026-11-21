import { useState } from "react";
import { Car, Disc3, Package, Sparkles } from "lucide-react";
import type { ItemCategory, Rarity } from "@/api/bridge";

interface ItemAvatarProps {
  name: string;
  rarity: Rarity;
  category: ItemCategory;
  iconSrc?: string;
  size?: "sm" | "md";
}

function rarityFrameClass(rarity: Rarity): string {
  if (rarity === "S") {
    return "bg-gradient-to-br from-[#543a14] via-[#271e15] to-[#111521] ring-1 ring-amber-400/80 text-amber-200";
  }
  if (rarity === "A") {
    return "bg-gradient-to-br from-[#3e2461] via-[#221936] to-[#111521] ring-1 ring-violet-400/70 text-violet-200";
  }
  return "bg-gradient-to-br from-[#1f344d] via-[#1a2434] to-[#121622] ring-1 ring-sky-400/50 text-sky-200";
}

function extractInitial(name: string): string {
  const trimmed = name.trim();
  if (!trimmed) return "?";
  return Array.from(trimmed)[0]?.toUpperCase() ?? "?";
}

export function ItemAvatar({ name, rarity, category, iconSrc, size = "sm" }: ItemAvatarProps) {
  const [failedSrc, setFailedSrc] = useState<string | null>(null);
  const showImage = Boolean(iconSrc) && failedSrc !== iconSrc;
  const isPortrait = category === "character" || category === "outfit";
  const sizeClass = size === "md" ? "h-9 w-9 rounded-xl text-sm" : "h-7 w-7 rounded-lg text-xs";
  const iconSize = size === "md" ? 16 : 13;

  return (
    <div
      className={`relative inline-flex shrink-0 items-center justify-center overflow-hidden shadow-xs select-none ${sizeClass} ${rarityFrameClass(
        rarity,
      )}`}
    >
      {showImage ? (
        <img
          src={iconSrc}
          alt={name}
          loading="lazy"
          decoding="async"
          onError={() => setFailedSrc(iconSrc ?? null)}
          className={
            isPortrait
              ? "h-full w-full object-cover object-top"
              : "h-full w-full object-contain p-0.5"
          }
        />
      ) : category === "arc" ? (
        <Disc3 size={iconSize} className="opacity-85" />
      ) : category === "vehicle" || category === "vehicle_module" ? (
        <Car size={iconSize} className="opacity-85" />
      ) : category === "character" ? (
        <span className="font-bold tracking-tight">{extractInitial(name)}</span>
      ) : category === "outfit" || category === "glider" ? (
        <Sparkles size={iconSize} className="opacity-85" />
      ) : (
        <Package size={iconSize} className="opacity-85" />
      )}
    </div>
  );
}
