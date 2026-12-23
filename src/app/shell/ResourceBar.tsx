import { Clock, DollarSign, Gem, Heart, MapPin, Moon, Plus, Star } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { useEffect, useState } from "react";

import { formatClock } from "../../lib/format";

interface ResourceSpec {
  id: string;
  label: string;
  icon: LucideIcon;
  iconClass: string;
  /** Phase 0 has no character, so values show an em dash until the engine is connected. */
  value: string;
  delta?: string;
}

const RESOURCES: ResourceSpec[] = [
  { id: "cash", label: "Cash", icon: DollarSign, iconClass: "text-cash", value: "$—", delta: "—/hr" },
  { id: "tokens", label: "Tokens", icon: Gem, iconClass: "text-cyan", value: "—" },
  { id: "respect", label: "Respect", icon: Star, iconClass: "text-gold", value: "—" },
  { id: "loyalty", label: "Loyalty", icon: Heart, iconClass: "text-crimson-bright", value: "—" },
];

const NOT_YET = "Resource actions arrive with the game engine in Phase 4";

export function ResourceBar() {
  const [now, setNow] = useState(() => new Date());

  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), 30_000);
    return () => window.clearInterval(timer);
  }, []);

  return (
    <div className="flex h-[44px] shrink-0 items-center justify-between border-b border-line bg-base px-4">
      <div className="flex items-center gap-0" role="list" aria-label="Resources">
        {RESOURCES.map(({ id, label, icon: Icon, iconClass, value, delta }, index) => (
          <div
            key={id}
            role="listitem"
            className={`flex items-center gap-2 pr-4 ${
              index > 0 ? "border-l border-line-subtle pl-4" : ""
            }`}
            aria-label={label}
          >
            <Icon size={18} strokeWidth={2} className={iconClass} aria-hidden />
            <span className="tabular text-[17px] font-bold leading-none text-ink">{value}</span>
            {delta ? (
              <span className="tabular text-[12px] font-semibold leading-none text-cash">{delta}</span>
            ) : null}
            <button
              type="button"
              className="icon-btn ml-1"
              disabled
              title={`${label}: ${NOT_YET}`}
              aria-label={`${label} actions: ${NOT_YET}`}
            >
              <Plus size={14} strokeWidth={2} aria-hidden />
            </button>
          </div>
        ))}
      </div>

      <div className="flex items-center gap-4 text-[12.5px] text-ink-2">
        <div className="flex items-center gap-2" aria-label="Local time">
          <Clock size={15} className="text-ink-3" aria-hidden />
          <span className="tabular">{formatClock(now)}</span>
          <Moon size={14} className="text-ink-3" aria-hidden />
        </div>
        <div className="flex items-center gap-1.5" aria-label="Location">
          <MapPin size={15} className="text-ink-3" aria-hidden />
          <span>No city selected</span>
        </div>
      </div>
    </div>
  );
}
