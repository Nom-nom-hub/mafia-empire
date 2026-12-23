import {
  Bell,
  Briefcase,
  Building2,
  ChevronDown,
  Crosshair,
  Crown,
  Home,
  MapPin,
  MoreHorizontal,
  ShoppingCart,
  Swords,
  Users,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";

interface NavTab {
  id: string;
  label: string;
  icon: LucideIcon;
  active?: boolean;
}

/** Top navigation groups. Screens inside each group arrive in Phase 5. */
export const NAV_TABS: NavTab[] = [
  { id: "home", label: "Home", icon: Home, active: true },
  { id: "empire", label: "My Empire", icon: Building2 },
  { id: "crimes", label: "Crimes", icon: Crosshair },
  { id: "businesses", label: "Businesses", icon: Briefcase },
  { id: "territory", label: "Territory", icon: MapPin },
  { id: "crew", label: "Crew", icon: Users },
  { id: "wars", label: "Wars", icon: Swords },
  { id: "marketplace", label: "Marketplace", icon: ShoppingCart },
  { id: "more", label: "More", icon: MoreHorizontal },
];

const NOT_YET = "This screen arrives in Phase 5";

export function TopNav() {
  return (
    <header className="flex h-[64px] shrink-0 items-stretch border-b border-line bg-nav">
      <div className="flex w-[292px] shrink-0 items-center gap-2.5 pl-4 pr-2">
        <Crown size={26} strokeWidth={1.75} className="shrink-0 text-gold" aria-hidden />
        <div className="whitespace-nowrap leading-none">
          <div className="font-brand text-[20px] font-bold leading-[24px] tracking-[0.02em] text-ink">
            THE MAFIA EMPIRE
          </div>
          <div className="mt-[5px] text-[9px] font-semibold uppercase leading-none tracking-[0.22em] text-ink-3">
            Build · Control · Dominate
          </div>
        </div>
      </div>

      <nav aria-label="Main" className="flex flex-1 items-stretch overflow-hidden">
        {NAV_TABS.map(({ id, label, icon: Icon, active }) => (
          <button
            key={id}
            type="button"
            disabled={!active}
            aria-current={active ? "page" : undefined}
            title={active ? undefined : `${label}: ${NOT_YET}`}
            className={
              active
                ? "relative flex w-[78px] shrink-0 flex-col items-center justify-center gap-1.5 border-b-[3px] border-crimson-bright text-ink [background:var(--grad-crimson)]"
                : "flex w-[78px] shrink-0 flex-col items-center justify-center gap-1.5 text-ink-2 opacity-60 disabled:cursor-not-allowed"
            }
          >
            <Icon size={19} strokeWidth={1.75} aria-hidden />
            <span className="text-[13px] font-medium leading-none">{label}</span>
          </button>
        ))}
      </nav>

      <div className="flex shrink-0 items-center gap-4 pr-4">
        <button
          type="button"
          className="icon-btn h-8 w-8"
          aria-label={`Notifications: ${NOT_YET}`}
          title={`Notifications: ${NOT_YET}`}
          disabled
        >
          <Bell size={18} strokeWidth={1.75} aria-hidden />
        </button>
        <div className="flex items-center gap-2.5" aria-label="Profile">
          <div className="flex h-8 w-8 items-center justify-center rounded-full border border-line-strong bg-panel-raised text-ink-3">
            <Users size={15} aria-hidden />
          </div>
          <div className="leading-tight">
            <div className="text-[13px] font-semibold text-ink">No profile</div>
            <div className="text-[11px] font-semibold text-rank">—</div>
          </div>
          <ChevronDown size={15} className="text-ink-3" aria-hidden />
        </div>
      </div>
    </header>
  );
}
