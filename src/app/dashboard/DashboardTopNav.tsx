import {
  Bell,
  Briefcase,
  Building2,
  ChevronDown,
  CircleHelp,
  Crosshair,
  Crown,
  Home,
  ListChecks,
  MapPin,
  MoreHorizontal,
  Server,
  ShieldAlert,
  Swords,
  Users,
  Zap,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { useRef, useState } from "react";
import { useNavigate } from "react-router-dom";

import type { DashboardView } from "../../lib/ipc";

export type NavTabId =
  | "home"
  | "crimes"
  | "businesses"
  | "crew"
  | "properties"
  | "territory"
  | "wars"
  | "police"
  | "more";

interface NavTab {
  id: string;
  label: string;
  icon: LucideIcon;
  route?: string;
}

const NAV_TABS: NavTab[] = [
  { id: "home", label: "Home", icon: Home, route: "/" },
  { id: "properties", label: "Properties", icon: Building2, route: "/properties" },
  { id: "crimes", label: "Crimes", icon: Crosshair, route: "/crimes" },
  { id: "businesses", label: "Businesses", icon: Briefcase, route: "/businesses" },
  { id: "territory", label: "Territory", icon: MapPin, route: "/territory" },
  { id: "crew", label: "Crew", icon: Users, route: "/crew" },
  { id: "wars", label: "Wars", icon: Swords, route: "/wars" },
  { id: "police", label: "Police", icon: ShieldAlert, route: "/police" },
  { id: "more", label: "More", icon: MoreHorizontal },
];

const MORE_ITEMS: { label: string; description: string; icon: LucideIcon; route: string }[] = [
  {
    label: "Campaign Tracks",
    description: "Milestones, tokens and experience",
    icon: ListChecks,
    route: "/progression",
  },
  {
    label: "Events",
    description: "Active world events and timers",
    icon: Zap,
    route: "/events",
  },
  {
    label: "Help & Controls",
    description: "How to play and where saves live",
    icon: CircleHelp,
    route: "/help",
  },
  {
    label: "System",
    description: "Version, storage proof and design tokens",
    icon: Server,
    route: "/system",
  },
];

export interface DashboardTopNavProps {
  view: DashboardView;
  activeTab: NavTabId;
  onNotice: (message: string) => void;
}

/** Top navigation filled with live player data. Every tab and menu item opens a real screen. */
export function DashboardTopNav({ view, activeTab }: DashboardTopNavProps) {
  const navigate = useNavigate();
  const [bellOpen, setBellOpen] = useState(false);
  const [moreOpen, setMoreOpen] = useState(false);
  const moreButtonRef = useRef<HTMLButtonElement | null>(null);
  const unread = view.notifications.unread;
  const portrait = `/assets/portrait-${view.character.portraitId}.jpg`;
  const moreActive = activeTab === "more";

  return (
    <header className="relative flex h-[64px] shrink-0 items-stretch border-b border-line bg-nav">
      <div className="flex w-[250px] shrink-0 items-center gap-2.5 pl-4 pr-2 2xl:w-[292px]">
        <Crown size={26} strokeWidth={1.75} className="shrink-0 text-gold" aria-hidden />
        <div className="whitespace-nowrap leading-none">
          <div className="font-brand text-[19px] font-bold leading-[24px] tracking-[0.02em] text-ink 2xl:text-[20px]">
            THE MAFIA EMPIRE
          </div>
          <div className="mt-[5px] text-[9px] font-semibold uppercase leading-none tracking-[0.22em] text-ink-3">
            Build · Control · Dominate
          </div>
        </div>
      </div>

      <nav aria-label="Main" className="flex min-w-0 flex-1 items-stretch">
        {NAV_TABS.map(({ id, label, icon: Icon, route }) => {
          const active = id === activeTab || (id === "more" && moreActive);
          const isMore = id === "more";
          return (
            <div
              key={id}
              className="relative flex"
              onKeyDown={(event) => {
                if (isMore && moreOpen && event.key === "Escape") {
                  event.stopPropagation();
                  setMoreOpen(false);
                  moreButtonRef.current?.focus();
                }
              }}
            >
              <button
                ref={isMore ? moreButtonRef : undefined}
                type="button"
                aria-current={active && !isMore ? "page" : undefined}
                aria-expanded={isMore ? moreOpen : undefined}
                aria-haspopup={isMore ? "menu" : undefined}
                title={active && !isMore ? label : route ? `Open ${label}` : "Open more screens"}
                onClick={() => {
                  if (isMore) {
                    setMoreOpen((open) => !open);
                    return;
                  }
                  setMoreOpen(false);
                  if (route && !active) {
                    navigate(route);
                  }
                }}
                className={
                  active
                    ? "relative flex w-[68px] shrink-0 flex-col items-center justify-center gap-1.5 border-b-[3px] border-crimson-bright text-ink [background:var(--grad-crimson)] 2xl:w-[78px]"
                    : "flex w-[68px] shrink-0 flex-col items-center justify-center gap-1.5 text-ink-2 transition-colors duration-[110ms] hover:text-ink 2xl:w-[78px]"
                }
              >
                <Icon size={19} strokeWidth={1.75} aria-hidden />
                <span className="text-[12px] font-medium leading-none 2xl:text-[13px]">{label}</span>
              </button>
              {isMore && moreOpen ? (
                <div
                  className="panel absolute left-0 top-[60px] z-30 w-[250px] p-2"
                  role="menu"
                  aria-label="More screens"
                >
                  {MORE_ITEMS.map(({ label: itemLabel, description, icon: ItemIcon, route: itemRoute }) => (
                    <button
                      key={itemRoute}
                      type="button"
                      role="menuitem"
                      className="flex w-full items-start gap-2.5 rounded-[5px] px-2.5 py-2 text-left transition-colors duration-[110ms] hover:bg-hover"
                      onClick={() => {
                        setMoreOpen(false);
                        navigate(itemRoute);
                      }}
                    >
                      <ItemIcon size={16} strokeWidth={1.75} className="mt-0.5 shrink-0 text-gold" aria-hidden />
                      <span className="min-w-0">
                        <span className="block text-[12.5px] font-semibold text-ink">{itemLabel}</span>
                        <span className="block text-[10.5px] leading-[14px] text-ink-3">{description}</span>
                      </span>
                    </button>
                  ))}
                </div>
              ) : null}
            </div>
          );
        })}
      </nav>

      <div className="relative flex shrink-0 items-center gap-3 pr-4 2xl:gap-4">
        <button
          type="button"
          className="icon-btn relative h-8 w-8"
          aria-label={`Notifications: ${unread} unread`}
          aria-expanded={bellOpen}
          onClick={() => {
            setMoreOpen(false);
            setBellOpen((open) => !open);
          }}
        >
          <Bell size={18} strokeWidth={1.75} aria-hidden />
          {unread > 0 ? (
            <span className="tabular absolute -right-1.5 -top-1.5 flex h-[17px] min-w-[17px] items-center justify-center rounded-full bg-crimson-bright px-1 text-[10px] font-bold leading-none text-white">
              {unread}
            </span>
          ) : null}
        </button>
        {bellOpen ? (
          <div
            className="panel absolute right-4 top-[56px] z-30 w-[280px] p-3"
            role="dialog"
            aria-label="Notifications"
          >
            <div className="label-caps mb-2">Notifications</div>
            {view.notifications.items.length === 0 ? (
              <p className="text-[12px] text-ink-2">No notifications yet.</p>
            ) : (
              <ul className="space-y-2">
                {view.notifications.items.map((item) => (
                  <li key={item.id} className="flex items-start gap-2">
                    <span
                      className={`mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full ${
                        item.read ? "bg-ink-3" : "bg-crimson-bright"
                      }`}
                      aria-hidden
                    />
                    <div className="min-w-0">
                      <div className="text-[12.5px] font-semibold leading-[17px] text-ink">
                        {item.title}
                      </div>
                      <div className="text-[11px] text-ink-3">
                        {item.read ? "Read" : "Unread"} · {item.kind}
                      </div>
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </div>
        ) : null}

        <div className="flex items-center gap-2.5" aria-label="Profile">
          <div className="relative">
            <img
              src={portrait}
              alt=""
              className="h-8 w-8 rounded-full border border-line-strong object-cover object-top"
            />
            <span
              className="absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full border-2 border-nav bg-cash"
              aria-hidden
            />
          </div>
          <div className="leading-tight">
            <div className="text-[13px] font-semibold text-ink">{view.player.displayName}</div>
            <div className="text-[11px] font-semibold text-rank">{view.character.rankName}</div>
          </div>
          <ChevronDown size={15} className="text-ink-3" aria-hidden />
        </div>
      </div>
    </header>
  );
}
