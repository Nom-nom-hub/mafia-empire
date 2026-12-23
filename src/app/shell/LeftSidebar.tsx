import {
  Building2,
  Crosshair,
  Crown,
  DollarSign,
  MapPin,
  Shield,
  Star,
  Trophy,
  Users,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";

interface ProfileStat {
  icon: LucideIcon;
  iconClass: string;
  label: string;
  value: string;
}

const PROFILE_STATS: ProfileStat[] = [
  { icon: Star, iconClass: "text-gold", label: "Reputation", value: "—" },
  { icon: Shield, iconClass: "text-gold", label: "Respect", value: "—" },
  { icon: DollarSign, iconClass: "text-cash", label: "Money", value: "—" },
  { icon: Crown, iconClass: "text-gold", label: "Rank", value: "—" },
  { icon: Users, iconClass: "text-ink-2", label: "Crew", value: "—" },
];

const QUICK_ACTIONS: { label: string; icon: LucideIcon; primary?: boolean }[] = [
  { label: "Start a Job", icon: Crosshair, primary: true },
  { label: "Manage Business", icon: Building2 },
  { label: "Recruit Member", icon: Users },
  { label: "View Territory", icon: MapPin },
  { label: "Claim Rewards", icon: Trophy },
];

const NOT_YET = "Arrives in Phase 4–5";

export function LeftSidebar() {
  return (
    <aside className="hidden w-[280px] shrink-0 flex-col gap-[10px] overflow-y-auto xl:flex">
      {/* Profile card */}
      <section className="panel-card overflow-hidden" aria-label="Profile">
        <div className="flex h-[132px] items-center justify-center border-b border-line-subtle bg-[radial-gradient(120%_100%_at_50%_0%,rgba(194,26,44,0.32),transparent_62%)]">
          <div className="flex h-[84px] w-[84px] items-center justify-center rounded-full border border-line-strong bg-panel-raised/80 text-ink-3">
            <Shield size={34} strokeWidth={1.5} aria-hidden />
          </div>
        </div>
        <div className="px-4 pb-4 pt-3">
          <div className="flex items-center gap-1.5">
            <Crown size={15} className="text-gold" aria-hidden />
            <span className="text-[16px] font-bold leading-none text-ink">No character</span>
          </div>
          <div className="mt-1.5 text-[13px] font-semibold leading-none text-rank">—</div>

          <dl className="mt-3 space-y-[7px]">
            {PROFILE_STATS.map(({ icon: Icon, iconClass, label, value }) => (
              <div key={label} className="flex items-center gap-2">
                <Icon size={14} strokeWidth={1.75} className={iconClass} aria-hidden />
                <dt className="flex-1 text-[12.5px] text-ink-2">{label}</dt>
                <dd className="tabular text-[13.5px] font-semibold text-ink">{value}</dd>
              </div>
            ))}
          </dl>

          <div className="mt-3.5">
            <div className="mb-1.5 flex items-center justify-between">
              <span className="text-[11px] font-semibold text-ink-2">Progression</span>
              <span className="tabular text-[11px] text-ink-3">— / —</span>
            </div>
            <div
              className="progress"
              role="progressbar"
              aria-label="Progression"
              aria-valuemin={0}
              aria-valuemax={5000}
              aria-valuenow={0}
            >
              <span style={{ width: "0%" }} />
            </div>
          </div>

          <p className="mt-3 text-[11px] leading-[15px] text-ink-3">
            Character Creation arrives in Phase 4. Until then this card shows no game
            values.
          </p>
        </div>
      </section>

      {/* Quick actions */}
      <section className="panel p-3.5" aria-label="Quick Actions">
        <h2 className="mb-2.5 flex items-center gap-1.5 text-[12.5px] font-semibold text-ink">
          <Crosshair size={14} className="text-ink-2" aria-hidden />
          Quick Actions
        </h2>
        <div className="flex flex-col gap-1.5">
          {QUICK_ACTIONS.map(({ label, icon: Icon, primary }) => (
            <button
              key={label}
              type="button"
              disabled
              title={`${label}: ${NOT_YET}`}
              className={
                primary
                  ? "btn btn-primary h-8 w-full justify-start px-2.5 text-[12.5px]"
                  : "flex h-8 w-full items-center gap-2 rounded-[5px] border border-line bg-panel-raised px-2.5 text-[12.5px] font-semibold text-ink transition-colors duration-[110ms]"
              }
            >
              <Icon size={15} strokeWidth={1.75} aria-hidden />
              {label}
            </button>
          ))}
        </div>
      </section>

      {/* Progression panel. Same frame as the reference image's VIP card, but no
          real-money wording: tokens are earned only by playing. */}
      <section className="panel-gold p-3.5" aria-label="Empire Progression">
        <div className="flex items-center gap-3">
          <div className="flex h-[48px] w-[48px] shrink-0 items-center justify-center rounded-[5px] border border-gold-line bg-[rgba(210,165,72,0.10)]">
            <Crown size={26} strokeWidth={1.75} className="text-gold" aria-hidden />
          </div>
          <div className="min-w-0 flex-1">
            <div className="text-[15px] font-bold leading-tight text-gold-bright">
              Empire Progression
            </div>
            <div className="mt-0.5 text-[11px] leading-[15px] text-ink-2">
              Earned by playing. Never bought.
            </div>
            <button
              type="button"
              className="btn btn-gold mt-2 h-[28px] px-3 text-[11px] font-bold"
              disabled
              title={`Progression tracks: ${NOT_YET}`}
            >
              View Tracks
            </button>
          </div>
        </div>
      </section>
    </aside>
  );
}
