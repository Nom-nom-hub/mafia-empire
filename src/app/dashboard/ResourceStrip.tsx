import { Clock, DollarSign, Gem, Heart, MapPin, Plus, Star, Zap } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { useState } from "react";
import { useNavigate } from "react-router-dom";

import { formatClock } from "../../lib/format";
import type { DashboardView } from "../../lib/ipc";
import { LoyaltyDialog, RespectDialog } from "./GamePanels";
import { WeatherGlyph } from "./icons";

type PanelId = "respect" | "loyalty" | null;

interface ResourceCell {
  id: string;
  label: string;
  icon: LucideIcon;
  iconClass: string;
  value: string;
  valueClass?: string;
  delta?: string;
  plusTitle: string;
  plusLabel: string;
  onClick: () => void;
}

export interface ResourceStripProps {
  view: DashboardView;
}

/** Resource bar: cash from the ledger, energy, tokens, respect, loyalty, world time and place. */
export function ResourceStrip({ view }: ResourceStripProps) {
  const navigate = useNavigate();
  const { resources, world } = view;
  const [panel, setPanel] = useState<PanelId>(null);

  const cells: ResourceCell[] = [
    {
      id: "cash",
      label: "Cash",
      icon: DollarSign,
      iconClass: "text-cash",
      value: resources.cashDisplay,
      delta: resources.cashPerHourDisplay,
      plusTitle: "Open the business and property screens to collect income and grow cash.",
      plusLabel: "Cash actions",
      onClick: () => navigate("/businesses"),
    },
    {
      id: "energy",
      label: "Energy",
      icon: Zap,
      iconClass: "text-gold",
      value: resources.energyDisplay,
      delta: resources.energyRegenDisplay,
      plusTitle: "Open Campaign Tracks to spend Empire Tokens on more energy and other perks.",
      plusLabel: "Energy actions",
      onClick: () => navigate("/progression"),
    },
    {
      id: "tokens",
      label: "Empire Tokens",
      icon: Gem,
      iconClass: "text-cyan",
      value: resources.tokensDisplay,
      plusTitle: "Open Campaign Tracks. Tokens are earned only by playing and are never bought.",
      plusLabel: "Empire Tokens actions",
      onClick: () => navigate("/progression"),
    },
    {
      id: "respect",
      label: "Respect",
      icon: Star,
      iconClass: "text-gold",
      value: resources.respectDisplay,
      plusTitle: "How to earn respect and your standing against the five rivals.",
      plusLabel: "Respect actions",
      onClick: () => setPanel("respect"),
    },
    {
      id: "loyalty",
      label: "Loyalty",
      icon: Heart,
      iconClass: "text-crimson-bright",
      value: resources.loyaltyDisplay,
      valueClass: "text-crimson-text",
      plusTitle: "Open the crew loyalty list.",
      plusLabel: "Loyalty actions",
      onClick: () => setPanel("loyalty"),
    },
  ];

  return (
    <>
      <div className="flex h-[44px] shrink-0 items-center justify-between gap-3 border-b border-line bg-base px-4">
        <div className="flex min-w-0 items-center gap-0" role="list" aria-label="Resources">
          {cells.map(({ id, label, icon: Icon, iconClass, value, valueClass, delta, plusTitle, plusLabel, onClick }, index) => (
            <div
              key={id}
              role="listitem"
              className={`flex shrink-0 items-center gap-1.5 pr-2 2xl:gap-2 2xl:pr-4 ${
                index > 0 ? "border-l border-line-subtle pl-2 2xl:pl-4" : ""
              }`}
              aria-label={label}
            >
              <Icon size={18} strokeWidth={2} className={iconClass} aria-hidden />
              <span className={`tabular whitespace-nowrap text-[14px] font-bold leading-none 2xl:text-[17px] ${valueClass ?? "text-ink"}`}>
                {value}
              </span>
              {delta ? (
                <span
                  className={`tabular hidden text-[11.5px] font-semibold leading-none 2xl:inline ${
                    id === "cash" ? "text-cash" : "text-ink-3"
                  }`}
                >
                  {delta}
                </span>
              ) : null}
              <button
                type="button"
                className="icon-btn ml-0.5"
                title={plusTitle}
                aria-label={plusLabel}
                onClick={onClick}
              >
                <Plus size={14} strokeWidth={2} aria-hidden />
              </button>
            </div>
          ))}
        </div>

        <div className="flex shrink-0 items-center gap-2.5 text-[12px] text-ink-2 2xl:gap-4 2xl:text-[12.5px]">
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

      {panel === "respect" ? <RespectDialog view={view} onClose={() => setPanel(null)} /> : null}
      {panel === "loyalty" ? <LoyaltyDialog view={view} onClose={() => setPanel(null)} /> : null}
    </>
  );
}
