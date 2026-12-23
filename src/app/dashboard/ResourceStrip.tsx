import { Clock, DollarSign, Gem, Heart, MapPin, Plus, Star } from "lucide-react";
import type { LucideIcon } from "lucide-react";

import { formatClock } from "../../lib/format";
import type { DashboardView } from "../../lib/ipc";
import { WeatherGlyph } from "./icons";

interface ResourceCell {
  id: string;
  label: string;
  icon: LucideIcon;
  iconClass: string;
  value: string;
  valueClass?: string;
  delta?: string;
  plusTitle: string;
}

export interface ResourceStripProps {
  view: DashboardView;
  onNotice: (message: string) => void;
}

/** Resource bar: cash from the ledger, tokens, respect, loyalty, world time and place. */
export function ResourceStrip({ view, onNotice }: ResourceStripProps) {
  const { resources, world } = view;
  const cells: ResourceCell[] = [
    {
      id: "cash",
      label: "Cash",
      icon: DollarSign,
      iconClass: "text-cash",
      value: resources.cashDisplay,
      delta: resources.cashPerHourDisplay,
      plusTitle: "Cash actions open with the business screens in a later phase.",
    },
    {
      id: "tokens",
      label: "Empire Tokens",
      icon: Gem,
      iconClass: "text-cyan",
      value: resources.tokensDisplay,
      plusTitle: "Empire Tokens are earned by playing. The rewards screen opens in a later phase.",
    },
    {
      id: "respect",
      label: "Respect",
      icon: Star,
      iconClass: "text-gold",
      value: resources.respectDisplay,
      plusTitle: "Respect actions open with the crew screens in a later phase.",
    },
    {
      id: "loyalty",
      label: "Loyalty",
      icon: Heart,
      iconClass: "text-crimson-bright",
      value: resources.loyaltyDisplay,
      valueClass: "text-crimson-text",
      plusTitle: "Loyalty actions open with the crew screens in a later phase.",
    },
  ];

  return (
    <div className="flex h-[44px] shrink-0 items-center justify-between gap-3 border-b border-line bg-base px-4">
      <div className="flex min-w-0 items-center gap-0" role="list" aria-label="Resources">
        {cells.map(({ id, label, icon: Icon, iconClass, value, valueClass, delta, plusTitle }, index) => (
          <div
            key={id}
            role="listitem"
            className={`flex shrink-0 items-center gap-2 pr-3 2xl:pr-4 ${
              index > 0 ? "border-l border-line-subtle pl-3 2xl:pl-4" : ""
            }`}
            aria-label={label}
          >
            <Icon size={18} strokeWidth={2} className={iconClass} aria-hidden />
            <span className={`tabular text-[16px] font-bold leading-none 2xl:text-[17px] ${valueClass ?? "text-ink"}`}>
              {value}
            </span>
            {delta ? (
              <span className="tabular text-[12px] font-semibold leading-none text-cash">{delta}</span>
            ) : null}
            <button
              type="button"
              className="icon-btn ml-0.5"
              title={plusTitle}
              aria-label={`${label} actions`}
              onClick={() => onNotice(plusTitle)}
            >
              <Plus size={14} strokeWidth={2} aria-hidden />
            </button>
          </div>
        ))}
      </div>

      <div className="flex shrink-0 items-center gap-3 text-[12.5px] text-ink-2 2xl:gap-4">
        <div className="flex items-center gap-2" aria-label="World clock">
          <Clock size={15} className="text-ink-3" aria-hidden />
          <span className="tabular whitespace-nowrap">{formatClock(new Date(world.nowMs))}</span>
          <WeatherGlyph code={world.weather.code} size={15} className="text-ink-3" />
        </div>
        <div className="flex items-center gap-1.5" aria-label="Location and weather">
          <MapPin size={15} className="shrink-0 text-crimson-bright" aria-hidden />
          <span className="whitespace-nowrap font-medium text-ink">
            {world.cityName}, {world.districtName}
          </span>
          <span
            className="ml-1 inline-flex h-[22px] items-center gap-1 rounded-[4px] border border-line bg-panel-raised px-2 text-[11.5px] font-medium text-ink-2"
            title={`World weather: ${world.weather.label}, ${world.weather.tempC}°C`}
          >
            <WeatherGlyph code={world.weather.code} size={13} className="text-cyan" />
            {world.weather.display}
          </span>
        </div>
      </div>
    </div>
  );
}
