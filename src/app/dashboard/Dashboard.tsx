import {
  Building2,
  Clock,
  Crown,
  MapPin,
  MessageCircle,
  Send,
  Shield,
  Star,
  Trophy,
  UserPlus,
  Users,
  Crosshair,
  Zap,
  CheckCircle2,
  Circle,
  ListChecks,
  Swords,
  Target,
  TriangleAlert,
  X,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { useState } from "react";
import { useNavigate } from "react-router-dom";

import type { DashboardView, LoadInfo } from "../../lib/ipc";
import { accentClass, Glyph, WeatherGlyph } from "./icons";

export interface DashboardProps {
  view: DashboardView;
  load: LoadInfo;
  onNotice: (message: string) => void;
}

function SectionTitle({
  icon: Icon,
  iconClass,
  title,
  action,
  actionTitle,
  onAction,
}: {
  icon?: LucideIcon;
  iconClass?: string;
  title: string;
  action?: string;
  actionTitle?: string;
  onAction?: () => void;
}) {
  return (
    <div className="mb-2.5 flex items-center gap-2">
      {Icon ? <Icon size={16} strokeWidth={2} className={iconClass ?? "text-gold"} aria-hidden /> : null}
      <h2 className="text-[15px] font-bold leading-[20px] text-gold">{title}</h2>
      {action && onAction ? (
        <button
          type="button"
          className="link-gold ml-auto"
          title={actionTitle ?? `${title}: open ${action}`}
          onClick={onAction}
        >
          {action} →
        </button>
      ) : null}
    </div>
  );
}

/* ------------------------------------------------------------------ left */

function LeftColumn({ view, onNotice }: DashboardProps) {
  const navigate = useNavigate();
  const { character, progression } = view;
  const portrait = `/assets/portrait-${character.portraitId}.jpg`;
  const progressPct = Math.min(100, Math.max(0, character.xpProgressBps / 100));
  const tokenPct = Math.min(100, Math.max(0, progression.tokensProgressBps / 100));

  const quickActions: { label: string; icon: LucideIcon; primary?: boolean; route?: string }[] = [
    { label: "Start a Job", icon: Crosshair, primary: true, route: "/crimes" },
    { label: "Manage Business", icon: Building2, route: "/businesses" },
    { label: "Recruit Member", icon: UserPlus },
    { label: "View Territory", icon: MapPin, route: "/territory" },
    { label: "Claim Rewards", icon: Trophy },
  ];

  return (
    <aside className="flex min-h-0 flex-col gap-[10px] overflow-y-auto pr-0.5" aria-label="Profile and actions">
      {/* Profile card */}
      <section className="panel-card shrink-0 overflow-hidden" aria-label="Profile">
        <div className="relative h-[152px]">
          <img src={portrait} alt={`Portrait of ${character.name}`} className="h-full w-full object-cover object-top" />
          <div className="absolute inset-0 bg-[linear-gradient(180deg,rgba(11,11,13,0)_30%,rgba(11,11,13,0.9)_100%)]" />
          <div className="absolute inset-x-3.5 bottom-2.5">
            <div className="flex items-center gap-1.5">
              <Crown size={16} strokeWidth={1.75} className="shrink-0 text-gold" aria-hidden />
              <span className="truncate text-[17px] font-bold leading-[22px] text-ink" title={character.name}>
                {character.name}
              </span>
            </div>
            <div className="mt-0.5 flex items-center gap-2 text-[12.5px] leading-none">
              <span className="font-semibold text-rank">{character.rankName}</span>
              <span className="text-ink-3" aria-hidden>
                ·
              </span>
              <span className="text-ink-2">{character.backgroundLabel}</span>
              <span className="tabular ml-auto text-[11px] font-semibold text-ink-2">
                Level {character.level}
              </span>
            </div>
          </div>
        </div>

        <div className="px-4 pb-4 pt-3.5">
          <dl className="space-y-[7px]">
            {character.profileRows.map((row) => {
              const accent = accentClass(row.accent);
              return (
                <div key={row.key} className="flex items-center gap-2">
                  <Glyph name={row.icon} className={accent.text} />
                  <dt className="flex-1 text-[12.5px] text-ink-2">{row.label}</dt>
                  <dd className="tabular max-w-[62%] truncate text-right text-[13px] font-semibold text-ink" title={row.value}>
                    {row.value}
                  </dd>
                </div>
              );
            })}
          </dl>

          <div className="mt-3.5">
            <div className="mb-1.5 flex items-center justify-between">
              <span className="text-[11px] font-semibold text-ink-2">Progression</span>
              <span className="tabular text-[11px] text-ink-3">{progression.xpDisplay}</span>
            </div>
            <div
              className="progress"
              role="progressbar"
              aria-label="Progression"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(progressPct)}
            >
              <span style={{ width: `${progressPct}%` }} />
            </div>
          </div>
        </div>
      </section>

      {/* Quick actions */}
      <section className="panel shrink-0 p-3.5" aria-label="Quick Actions">
        <h2 className="mb-2.5 flex items-center gap-1.5 text-[13px] font-semibold text-ink">
          <Crosshair size={14} strokeWidth={1.75} className="text-gold" aria-hidden />
          Quick Actions
        </h2>
        <div className="flex flex-col gap-1.5">
          {quickActions.map(({ label, icon: Icon, primary, route }) => (
            <button
              key={label}
              type="button"
              title={route ? `Open ${label}` : `${label}: this action arrives in a later phase`}
              onClick={() =>
                route
                  ? navigate(route)
                  : onNotice(`${label} opens in a later phase. The engine for that action is not built yet.`)
              }
              className={
                primary
                  ? "btn btn-primary h-[34px] w-full justify-start px-2.5 text-[12.5px]"
                  : "flex h-[34px] w-full items-center gap-2 rounded-[5px] border border-line bg-panel-raised px-2.5 text-[12.5px] font-semibold text-ink transition-colors duration-[110ms] hover:bg-hover"
              }
            >
              <Icon size={15} strokeWidth={1.75} aria-hidden />
              {label}
            </button>
          ))}
        </div>
      </section>

      {/* Gold-framed progression card (no real-money wording). */}
      <section className="panel-gold shrink-0 p-3.5" aria-label="Empire Progression">
        <div className="flex items-start gap-3">
          <div className="flex h-[48px] w-[48px] shrink-0 items-center justify-center rounded-[5px] border border-gold-line bg-[rgba(210,165,72,0.10)]">
            <Crown size={26} strokeWidth={1.75} className="text-gold" aria-hidden />
          </div>
          <div className="min-w-0 flex-1">
            <div className="text-[15px] font-bold leading-tight text-gold-bright">{progression.title}</div>
            <div className="mt-0.5 text-[11px] leading-[15px] text-ink-2">{progression.blurb}</div>
            <div className="mt-2 flex items-center justify-between">
              <span className="label-caps text-gold">Empire Tokens</span>
              <span className="tabular text-[11.5px] font-semibold text-gold-bright">{progression.tokensDisplay}</span>
            </div>
            <div
              className="mt-1 h-[5px] overflow-hidden rounded-full bg-[rgba(210,165,72,0.16)]"
              role="progressbar"
              aria-label="Empire Tokens progress"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(tokenPct)}
            >
              <span className="block h-full rounded-full bg-gold" style={{ width: `${tokenPct}%` }} />
            </div>
            <button
              type="button"
              className="btn btn-gold mt-2.5 h-[28px] px-3 text-[11px] font-bold"
              title="Progression tracks arrive in a later phase"
              onClick={() =>
                onNotice("Progression tracks open in a later phase. Tokens are earned only by playing.")
              }
            >
              View Tracks
            </button>
          </div>

        </div>
      </section>

      <section className="panel shrink-0 p-3.5" aria-label="Legacy record">
            <div className="flex items-center justify-between gap-2">
            <span className="label-caps text-gold">Legacy</span>
            {view.run.bestLegacy ? (
              <span className="truncate text-[10.5px] text-ink-3" title="Best finished run">
                Best {view.run.bestLegacy.rank} · {view.run.bestLegacy.score.toLocaleString("en-US")} pts
              </span>
            ) : (
              <span className="text-[10.5px] text-ink-3">No finished runs yet</span>
            )}
          </div>
          {view.run.bestLegacy ? (
            <div className="mt-1.5 rounded-[5px] border border-gold-line bg-[rgba(210,165,72,0.07)] px-2.5 py-1.5">
              <div className="flex items-center gap-2 text-[11.5px]">
                <Crown size={12} className="shrink-0 text-gold" aria-hidden />
                <span className="truncate font-semibold text-ink">
                  {view.run.bestLegacy.resultLabel} · {view.run.bestLegacy.rank}
                </span>
                <span className="tabular ml-auto shrink-0 font-bold text-gold-bright">
                  {view.run.bestLegacy.score.toLocaleString("en-US")}
                </span>
              </div>
              <div className="mt-0.5 truncate text-[10.5px] text-ink-3">
                Seed {view.run.bestLegacy.seed} · {view.run.bestLegacy.days} days ·{" "}
                {view.run.bestLegacy.dateLabel}
              </div>
            </div>
          ) : null}
          {view.run.legacyRuns.length > 0 ? (
            <ul className="mt-1.5 max-h-[112px] space-y-1 overflow-y-auto pr-0.5">
              {view.run.legacyRuns.slice(0, 5).map((run) => (
                <li
                  key={`${run.seed}-${run.endedDay}-${run.score}`}
                  className="flex items-center gap-2 rounded-[4px] border border-line-subtle bg-inset/60 px-2 py-1 text-[10.5px]"
                >
                  <span
                    className={`h-1.5 w-1.5 shrink-0 rounded-full ${
                      run.result === "victory" ? "bg-gold" : "bg-crimson-bright"
                    }`}
                    aria-hidden
                  />
                  <span className="min-w-0 flex-1 truncate text-ink-2">
                    Seed {run.seed} · {run.resultLabel} · {run.days}d · {run.rank}
                  </span>
                  <span className="tabular shrink-0 font-semibold text-ink">
                    {run.score.toLocaleString("en-US")}
                  </span>
                </li>
              ))}
            </ul>
          ) : null}
      </section>
    </aside>
  );
}


/* ------------------------------------------------------- campaign / run */

function MilestoneList({ view }: { view: DashboardView }) {
  return (
    <ul className="mt-2 space-y-1.5">
      {view.run.milestones.map((milestone) => (
        <li
          key={milestone.id}
          className={`flex items-start gap-2.5 rounded-[5px] border px-2.5 py-2 ${
            milestone.completed
              ? "border-gold-line bg-[rgba(210,165,72,0.07)]"
              : "border-line-subtle bg-inset/50"
          }`}
        >
          {milestone.completed ? (
            <CheckCircle2 size={16} className="mt-0.5 shrink-0 text-gold" aria-hidden />
          ) : (
            <Circle size={16} className="mt-0.5 shrink-0 text-ink-3" aria-hidden />
          )}
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-baseline gap-x-2">
              <span className="text-[12px] font-semibold text-ink">
                {milestone.order}. {milestone.title}
              </span>
              <span className="text-[10.5px] text-ink-3">{milestone.rewardLabel}</span>
              {milestone.completed && milestone.completedDay ? (
                <span className="ml-auto text-[10.5px] font-semibold text-gold-bright">
                  Done day {milestone.completedDay}
                </span>
              ) : null}
            </div>
            <p className="mt-0.5 text-[11px] leading-[15px] text-ink-2">{milestone.detail}</p>
          </div>
        </li>
      ))}
    </ul>
  );
}

function CampaignPanel({ view }: { view: DashboardView }) {
  const { run } = view;
  const [showAll, setShowAll] = useState(false);
  const collapseWarning = run.collapseActive || run.collapseLine.startsWith("Collapse check:");
  const targetPct = Math.min(100, Math.max(0, (run.cityControl / Math.max(1, run.cityTargetBps)) * 100));
  const holdPct = Math.min(100, (run.holdDays / Math.max(1, run.holdDaysNeeded)) * 100);
  const stretchPct = Math.min(100, Math.max(0, (run.stretchControl / Math.max(1, run.stretchTargetBps)) * 100));
  const stretchHoldPct = Math.min(100, (run.stretchHoldDays / Math.max(1, run.stretchHoldDaysNeeded)) * 100);

  return (
    <section className="panel shrink-0 p-3.5" aria-label="City Campaign">
      <div className="flex flex-wrap items-center gap-2">
        <h2 className="flex items-center gap-2 text-[15px] font-bold text-gold">
          <Target size={16} strokeWidth={2} aria-hidden />
          City Campaign
        </h2>
        <span className="pill pill-neutral ml-auto">{run.resultLabel}</span>
      </div>

      <div className="mt-2.5 grid gap-2.5 lg:grid-cols-2">
        {/* Left: victory progress and next milestones */}
        <div className="min-w-0">
          <div className="rounded-[6px] border border-gold-line bg-[rgba(210,165,72,0.07)] p-2.5">
            <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1">
              <span className="text-[12px] font-semibold text-gold-bright">Boss of the City</span>
              <span className="tabular text-[12.5px] font-bold text-ink">{run.progressLine}</span>
            </div>
            <div
              className="progress mt-2 h-[6px]"
              role="progressbar"
              aria-label="City control toward 70 percent"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(targetPct)}
            >
              <span style={{ width: `${targetPct}%` }} />
            </div>
            <div className="mt-1.5 flex items-center gap-2 text-[11px] text-ink-2">
              <span>
                {run.bossCityDone
                  ? "Earned. Rivals are coming back for their districts; the run continues."
                  : run.holdDaysLeft > 0
                    ? `Hold ${run.cityTargetDisplay} for ${run.holdDaysLeft} more ${run.holdDaysLeft === 1 ? "day" : "days"} to earn it. Play continues.`
                    : `Hold ${run.cityTargetDisplay} for ${run.holdDaysNeeded} days to earn it. Play continues.`}
              </span>
              <span className="ml-auto inline-flex shrink-0 items-center gap-1.5">
                <span className="tabular font-semibold text-ink">
                  {run.holdDays}/{run.holdDaysNeeded} days
                </span>
                <span className="h-[5px] w-[44px] overflow-hidden rounded-full bg-[rgba(210,165,72,0.18)]" aria-hidden>
                  <span className="block h-full rounded-full bg-gold" style={{ width: `${holdPct}%` }} />
                </span>
              </span>
            </div>
            <div className="mt-2 flex flex-wrap items-center justify-between gap-x-3 gap-y-1 border-t border-gold-line/60 pt-2">
              <span className="text-[11.5px] font-semibold text-gold">
                Stretch · City Sovereign{run.stretchDone ? " (earned)" : ""}
              </span>
              <span className="tabular text-[11.5px] font-semibold text-ink">{run.stretchProgressLine}</span>
            </div>
            <div
              className="progress mt-1.5 h-[5px]"
              role="progressbar"
              aria-label="City control toward 90 percent"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(stretchPct)}
            >
              <span style={{ width: `${stretchPct}%` }} />
            </div>
            <div className="mt-1.5 flex items-center gap-2 text-[11px] text-ink-2">
              <span>
                {run.stretchDone
                  ? "City Sovereign earned. The run continues."
                  : run.stretchDaysLeft > 0
                    ? `Hold ${run.stretchTargetDisplay} for ${run.stretchDaysLeft} more ${run.stretchDaysLeft === 1 ? "day" : "days"}.`
                    : "Hold 90.0% for 20 days to earn it."}
              </span>
              <span className="ml-auto inline-flex shrink-0 items-center gap-1.5">
                <span className="tabular font-semibold text-ink">
                  {run.stretchHoldDays}/{run.stretchHoldDaysNeeded} days
                </span>
                <span className="h-[5px] w-[44px] overflow-hidden rounded-full bg-[rgba(210,165,72,0.18)]" aria-hidden>
                  <span className="block h-full rounded-full bg-gold" style={{ width: `${stretchHoldPct}%` }} />
                </span>
              </span>
            </div>
          </div>

          <div className="mt-2.5 rounded-[6px] border border-line bg-inset/40 p-2.5">
            <div className="flex items-center gap-2">
              <ListChecks size={14} className="text-gold" aria-hidden />
              <span className="text-[12px] font-semibold text-ink">Campaign milestones</span>
              <span className="text-[10.5px] text-ink-3">
                {run.milestones.filter((m) => m.completed).length}/{run.milestones.length} done
              </span>
              <button type="button" className="link-gold ml-auto" onClick={() => setShowAll(true)}>
                Full list →
              </button>
            </div>
            {run.nextMilestones.length > 0 ? (
              <ol className="mt-1.5 space-y-1.5">
                {run.nextMilestones.map((milestone) => (
                  <li
                    key={milestone.id}
                    className="rounded-[5px] border border-line bg-[rgba(8,8,10,0.45)] px-2.5 py-1.5"
                  >
                    <div className="flex items-baseline gap-2">
                      <span className="min-w-0 text-[11.5px] font-semibold leading-[15px] text-ink">
                        {milestone.order}. {milestone.title}
                      </span>
                      <span className="ml-auto shrink-0 text-[10px] text-gold">{milestone.rewardLabel}</span>
                    </div>
                    <p className="mt-0.5 text-[10.5px] leading-[14px] text-ink-2">{milestone.detail}</p>
                  </li>
                ))}
              </ol>
            ) : (
              <p className="mt-1.5 text-[11.5px] text-gold-bright">
                Every campaign milestone is complete.
              </p>
            )}
          </div>
        </div>

        {/* Right: rival race and losing-condition warnings */}
        <div className="min-w-0">
          <div
            className={`rounded-[6px] border p-2.5 ${
              run.rivalNearFinish
                ? "border-crimson/60 bg-[rgba(178,34,52,0.14)]"
                : "border-line bg-inset/50"
            }`}
          >
            <div className="flex items-center gap-2">
              <Swords
                size={14}
                className={run.rivalNearFinish ? "text-crimson-text" : "text-ink-2"}
                aria-hidden
              />
              <span className="text-[12px] font-semibold text-ink">Rival race</span>
              {run.rivalNearFinish ? (
                <span className="pill pill-crimson ml-auto">Rival near finish</span>
              ) : null}
            </div>
            <p
              className={`mt-1 text-[12px] leading-[17px] ${
                run.rivalNearFinish ? "font-semibold text-crimson-text" : "text-ink-2"
              }`}
            >
              {run.rivalRaceLine}
            </p>
            <ul className="mt-1.5 space-y-1">
              {run.rivals.slice(0, 3).map((rival) => (
                <li
                  key={rival.rivalId}
                  className={`flex items-center gap-2 rounded-[4px] border px-2 py-1 text-[11px] ${
                    rival.close
                      ? "border-crimson/50 bg-[rgba(178,34,52,0.10)]"
                      : "border-line-subtle bg-inset/40"
                  }`}
                >
                  <span className="min-w-0 flex-1 truncate font-semibold text-ink">{rival.rivalName}</span>
                  <span
                    className={`tabular shrink-0 font-semibold ${
                      rival.close ? "text-crimson-text" : "text-ink-2"
                    }`}
                  >
                    {rival.shareDisplay}
                  </span>
                  <span className="tabular shrink-0 text-ink-3">
                    {rival.holdDays > 0 ? `hold ${rival.holdDays}/${run.holdDaysNeeded}` : "no hold"}
                  </span>
                </li>
              ))}
            </ul>
          </div>

          <div className="mt-2.5 grid gap-1.5">
            <p
              className={`flex items-start gap-2 rounded-[5px] border px-2.5 py-1.5 text-[11.5px] leading-[16px] ${
                run.collapseActive
                  ? "border-crimson/60 bg-[rgba(178,34,52,0.14)] font-semibold text-crimson-text"
                  : collapseWarning
                    ? "border-gold-line bg-[rgba(210,165,72,0.07)] text-gold-bright"
                    : "border-line-subtle bg-inset/40 text-ink-2"
              }`}
            >
              <TriangleAlert size={13} className="mt-0.5 shrink-0" aria-hidden />
              <span>{run.collapseLine}</span>
            </p>
            <p
              className={`flex items-start gap-2 rounded-[5px] border px-2.5 py-1.5 text-[11.5px] leading-[16px] ${
                run.jailDaysServed > 0
                  ? "border-crimson/60 bg-[rgba(178,34,52,0.14)] font-semibold text-crimson-text"
                  : "border-line-subtle bg-inset/40 text-ink-2"
              }`}
            >
              <TriangleAlert size={13} className="mt-0.5 shrink-0" aria-hidden />
              <span>
                {run.jailDaysServed > 0
                  ? `Jail loss: ${run.jailDaysServed}/${run.jailDaysNeeded} days served in this run. Reach ${run.jailDaysNeeded} and the run ends.`
                  : `Jail loss: ${run.jailDaysServed}/${run.jailDaysNeeded} days served. Clean days: ${run.cleanDays}.`}
              </span>
            </p>
            <p
              className={`flex items-start gap-2 rounded-[5px] border px-2.5 py-1.5 text-[11.5px] leading-[16px] ${
                run.federalTaskForce
                  ? "border-crimson/60 bg-[rgba(178,34,52,0.14)] text-ink"
                  : "border-line-subtle bg-inset/40 text-ink-2"
              }`}
            >
              <Shield size={13} className="mt-0.5 shrink-0" aria-hidden />
              <span>{run.federalTaskForceLine}</span>
            </p>
          </div>
        </div>
      </div>

      {showAll ? (
        <div
          className="fixed inset-0 z-40 flex items-center justify-center bg-[rgba(4,4,6,0.78)] p-4"
          role="dialog"
          aria-modal="true"
          aria-label="All campaign milestones"
        >
          <div className="panel max-h-[86vh] w-full max-w-[620px] overflow-y-auto border-gold-line p-4">
            <div className="flex items-center gap-2">
              <ListChecks size={17} className="text-gold" aria-hidden />
              <h3 className="text-[16px] font-bold text-gold">Campaign milestones</h3>
              <span className="text-[11px] text-ink-3">
                {run.milestones.filter((m) => m.completed).length}/{run.milestones.length} done
              </span>
              <button
                type="button"
                className="btn btn-secondary ml-auto h-[26px] w-[28px] px-0"
                aria-label="Close milestone list"
                onClick={() => setShowAll(false)}
              >
                <X size={14} strokeWidth={2} aria-hidden />
              </button>
            </div>
            <p className="mt-1 text-[11.5px] leading-[16px] text-ink-2">
              Every milestone checks real state and pays once. Rewards land in your wallet or reputation.
            </p>
            <MilestoneList view={view} />
          </div>
        </div>
      ) : null}
    </section>
  );
}

/* ---------------------------------------------------------------- centre */

function CenterColumn({ view, load, onNotice }: DashboardProps) {
  const navigate = useNavigate();
  const { world, territory, organization, businesses, counts } = view;

  return (
    <main className="flex min-h-0 min-w-0 flex-col gap-[10px] overflow-y-auto pr-0.5" aria-label="Empire overview">
      {load.usedBackup ? (
        <div
          className="flex items-start gap-2 rounded-[6px] border border-gold-line bg-[rgba(210,165,72,0.10)] px-3 py-2 text-[12px] leading-[17px] text-gold-bright"
          role="status"
        >
          <Shield size={15} className="mt-0.5 shrink-0" aria-hidden />
          <span>{load.label}</span>
        </div>
      ) : null}

      {load.offlineCapped && load.catchUpLabel ? (
        <div
          className="flex items-start gap-2 rounded-[6px] border border-gold-line bg-[rgba(210,165,72,0.10)] px-3 py-2 text-[12px] leading-[17px] text-gold-bright"
          role="status"
        >
          <Clock size={15} className="mt-0.5 shrink-0" aria-hidden />
          <span>{load.catchUpLabel}</span>
        </div>
      ) : null}

      {/* Hero: city, district, weather */}
      <section className="relative h-[218px] shrink-0 overflow-hidden rounded-[6px] border border-line 2xl:h-[248px]" aria-label="City">
        <img src="/assets/city-hero.jpg" alt={`${world.cityName} skyline at night`} className="absolute inset-0 h-full w-full object-cover" />
        <div className="absolute inset-0 bg-[linear-gradient(180deg,rgba(8,8,10,0.34)_0%,rgba(8,8,10,0.1)_40%,rgba(8,8,10,0.9)_100%)]" />
        <div className="absolute left-4 top-3.5 flex items-center gap-2">
          <span
            className="pill pill-crimson"
            title={`${load.label} State hash ${load.stateHash}`}
          >
            {world.mode} world
          </span>
          <span className="pill pill-neutral border-line-strong bg-[rgba(8,8,10,0.6)] text-ink-2">
            {world.seasonLabel}
          </span>
          <span
            className="tabular inline-flex items-center gap-1.5 rounded-[999px] border border-line-strong bg-[rgba(8,8,10,0.6)] px-2.5 py-[3px] text-[11px] font-semibold leading-none text-ink-2"
            title="The world runs on the real clock, one 60 second tick at a time. This screen refreshes every 5 seconds."
            aria-label={`World tick: next tick in ${world.nextTickSeconds} seconds`}
          >
            <span className="relative flex h-1.5 w-1.5" aria-hidden>
              <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-cash opacity-60" />
              <span className="relative inline-flex h-1.5 w-1.5 rounded-full bg-cash" />
            </span>
            Next tick in {world.nextTickSeconds}s
          </span>
        </div>
        <div
          className="absolute right-4 top-3.5 inline-flex h-[28px] items-center gap-1.5 rounded-[5px] border border-line-strong bg-[rgba(8,8,10,0.66)] px-2.5 text-[12px] font-medium text-ink backdrop-blur-sm"
          aria-label="Weather"
        >
          <WeatherGlyph code={world.weather.code} size={15} className="text-cyan" />
          {world.weather.display}
        </div>
        <div className="absolute inset-x-4 bottom-3.5">
          <h1 className="flex items-center gap-2 font-display text-[34px] font-bold leading-[38px] tracking-[0.005em] text-ink drop-shadow-[0_2px_10px_rgba(0,0,0,0.8)]">
            <MapPin size={24} strokeWidth={2} className="shrink-0 text-crimson-bright" aria-hidden />
            {world.cityName}
          </h1>
          <p className="mt-0.5 text-[12.5px] text-ink-2">
            {world.districtName} · Day {world.day.toLocaleString("en-US")} · {territory.summary}
          </p>
        </div>
      </section>

      <CampaignPanel view={view} />

      {/* Territory control */}
      <section className="panel shrink-0 p-3.5" aria-label="Territory Control">
        <div className="flex items-center gap-3">
          <h2 className="flex items-center gap-2 text-[15px] font-bold text-gold">
            <MapPin size={16} strokeWidth={2} aria-hidden />
            Territory Control
          </h2>
          <span className="ml-auto flex items-baseline gap-2">
            <span className="tabular text-[18px] font-bold leading-none text-crimson-text">{territory.shareDisplay}</span>
            <span className="text-[11px] text-ink-3">city share</span>
          </span>
        </div>
        <p className="mt-1 text-[12px] leading-[17px] text-ink-2">{territory.summary}</p>
        <div className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1 rounded-[5px] border border-gold-line bg-[rgba(210,165,72,0.07)] px-2.5 py-1.5">
          <span className="flex items-center gap-1.5 text-[11px] font-semibold text-gold">
            <Trophy size={12} strokeWidth={2} aria-hidden />
            Boss of the City
          </span>
          <span className="tabular text-[12px] font-bold text-ink">{view.run.progressLine}</span>
          <span className="ml-auto text-[11px] text-ink-2">
            {view.run.rivalNearFinish
              ? `${view.run.rivalLeaderName} is closing in`
              : `Closest rival: ${view.run.rivalLeaderName} ${view.run.rivalLeaderDisplay}`}
          </span>
        </div>
        <div
          className="progress mt-2.5 h-[7px]"
          role="progressbar"
          aria-label="Territory share"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(territory.shareBps / 100)}
        >
          <span style={{ width: `${Math.min(100, Math.max(0, territory.shareBps / 100))}%` }} />
        </div>
        <div className="mt-2.5 flex flex-wrap items-center gap-x-4 gap-y-1.5">
          {territory.districts.map((district) => (
            <div key={district.id} className="flex items-center gap-1.5 text-[11.5px]">
              <span
                className={`h-2 w-2 rounded-full ${district.controlledByPlayer ? "bg-crimson-bright" : "bg-police"}`}
                aria-hidden
              />
              <span className="font-semibold text-ink">{district.name}</span>
              <span className="text-ink-3">
                {district.controllerName} · {Math.round(district.controlBps / 100)}%
              </span>
            </div>
          ))}
          <button
            type="button"
            className="link-gold ml-auto"
            title="Open the Districts view"
            onClick={() => navigate("/territory")}
          >
            View Map →
          </button>
        </div>
      </section>

      {/* Crew + businesses */}
      <div className="flex shrink-0 items-stretch gap-[10px]">
        {/* Crew crest */}
        <section className="panel-card w-[228px] shrink-0 p-3.5 2xl:w-[246px]" aria-label="Your Crew">
          <SectionTitle title="Your Crew" />
          {organization ? (
            <>
              <div className="flex items-start gap-3">
                <div className="shrink-0 rounded-[5px] border border-gold-line bg-[rgba(210,165,72,0.08)] p-[3px]">
                  <img
                    src={`/assets/crest-${organization.crestId}.jpg`}
                    alt={`${organization.name} crest`}
                    className="h-[64px] w-[64px] rounded-[3px] object-cover"
                  />
                </div>
                <div className="min-w-0 flex-1">
                  <div className="line-clamp-2 text-[13.5px] font-bold leading-[17px] text-ink" title={organization.name}>
                    {organization.name}
                  </div>
                  <div className="mt-1 flex items-center gap-1.5">
                    <span className="pill pill-gold">{organization.tag}</span>
                  </div>
                  <div className="mt-0.5 truncate text-[11px] text-ink-3" title={organization.homeDistrict}>
                    {organization.homeDistrict}
                  </div>
                </div>
              </div>
              <dl className="mt-2.5 space-y-[5px] text-[12px]">
                <div className="flex items-center gap-2">
                  <Users size={13} className="text-ink-2" aria-hidden />
                  <dt className="flex-1 text-ink-2">Members</dt>
                  <dd className="tabular font-semibold text-ink">{organization.memberCount}</dd>
                </div>
                <div className="flex items-center gap-2">
                  <Star size={13} className="text-gold" aria-hidden />
                  <dt className="flex-1 text-ink-2">Respect</dt>
                  <dd className="tabular font-semibold text-ink">{organization.respect}</dd>
                </div>
                <div className="flex items-center gap-2">
                  <Crown size={13} className="text-gold" aria-hidden />
                  <dt className="flex-1 text-ink-2">Leader</dt>
                  <dd className="max-w-[58%] truncate font-semibold text-ink" title={organization.leaderName}>
                    {organization.leaderName}
                  </dd>
                </div>
              </dl>
              <button
                type="button"
                className="btn btn-secondary mt-2.5 h-[28px] w-full text-[11.5px]"
                title="The crew screen arrives in Phase 5"
                onClick={() => onNotice("The crew screen opens in a later phase.")}
              >
                Go to Crew
              </button>
            </>
          ) : (
            <p className="text-[12px] text-ink-2">You do not lead a crew yet.</p>
          )}
        </section>

        {/* Businesses */}
        <section className="panel min-w-0 flex-1 p-3.5" aria-label="Your Businesses">
          <SectionTitle
            icon={Building2}
            title="Your Businesses"
            action="View All"
            actionTitle="Manage Business"
            onAction={() => navigate("/businesses")}
          />
          {businesses.length === 0 ? (
            <p className="text-[12px] text-ink-2">You do not own a business yet.</p>
          ) : (
            <ul className="space-y-2">
              {businesses.map((business) => (
                <li key={business.id}>
                  <button
                    type="button"
                    title={`Manage ${business.name}`}
                    onClick={() => navigate("/businesses")}
                    className="flex w-full items-center gap-2.5 rounded-[5px] border border-line-subtle bg-inset/70 p-2 text-left transition-colors duration-[110ms] hover:border-line-strong hover:bg-hover"
                  >
                  <img
                    src={`/assets/business-${business.thumbnailId}.jpg`}
                    alt=""
                    className="h-[46px] w-[62px] shrink-0 rounded-[4px] border border-line object-cover"
                  />
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-[13px] font-semibold leading-[17px] text-ink" title={business.name}>
                      {business.name}
                    </div>
                    <div className="truncate text-[11px] leading-[15px] text-ink-3">
                      {business.districtName} · {business.ownerLabel} · Tier {business.tier}
                    </div>
                    <div className="tabular text-[11.5px] font-semibold leading-[16px] text-gold">
                      {business.incomePerDayDisplay}
                    </div>
                  </div>
                  <div className="flex shrink-0 flex-col items-end gap-1.5">
                    <span className={business.active ? "pill pill-active" : "pill pill-neutral"}>
                      {business.statusLabel}
                    </span>
                    <span className="tabular text-[12px] font-semibold text-cash">{business.incomePerHourDisplay}</span>
                    {business.canCollect ? (
                      <span className="tabular text-[10.5px] font-semibold text-gold" title="Waiting to collect">
                        {business.pendingDisplay} to collect
                      </span>
                    ) : null}
                  </div>
                  </button>
                </li>
              ))}
            </ul>
          )}
          <p className="mt-2 text-[11px] leading-[15px] text-ink-3">
            {counts.businesses} owned · {counts.properties} {counts.properties === 1 ? "property" : "properties"} ·{" "}
            {counts.crimesDone} {counts.crimesDone === 1 ? "crime" : "crimes"} done
          </p>
        </section>
      </div>
    </main>
  );
}

/* ----------------------------------------------------------------- right */

function RightColumn({ view, onNotice }: { view: DashboardView; onNotice: (message: string) => void }) {
  const { events, stats, activity, chat } = view;
  const shownActivity = activity.slice(0, 3);

  return (
    <aside className="flex min-h-0 flex-col gap-[8px] overflow-y-auto pr-0.5" aria-label="Events, stats, activity and chat">
      {/* Active events */}
      <section className="panel-gradient shrink-0 p-3" aria-label="Active Events">
        <SectionTitle
          icon={Zap}
          iconClass="text-crimson-bright"
          title="Active Events"
          action="View All"
          onAction={() => onNotice("The events screen opens in a later phase.")}
        />
        {events.length === 0 ? (
          <p className="text-[12px] text-ink-2">No active events in this world.</p>
        ) : (
          <ul className="space-y-2.5">
            {events.map((event) => (
              <li key={event.id} className="flex gap-2.5">
                <img
                  src={`/assets/event-${event.thumbnailId}.jpg`}
                  alt=""
                  className="h-[52px] w-[78px] shrink-0 rounded-[4px] border border-line object-cover"
                />
                <div className="min-w-0 flex-1">
                  <div
                    className={`truncate text-[13px] font-bold leading-[17px] ${
                      event.style === "crimson" ? "text-crimson-text" : "text-gold-bright"
                    }`}
                    title={event.title}
                  >
                    {event.title}
                  </div>
                  <p className="line-clamp-2 text-[11px] leading-[14px] text-ink-2">{event.description}</p>
                  <div className="mt-0.5 flex items-center gap-1 text-[11px] font-medium text-ink-3">
                    <Clock size={11} strokeWidth={2} aria-hidden />
                    <span className={event.active ? "tabular" : "tabular text-ink-3"}>
                      {event.endsInDisplay}
                    </span>
                    <span className="ml-auto">{event.scopeLabel}</span>
                  </div>
                </div>
              </li>
            ))}
          </ul>
        )}
      </section>

      {/* Your stats */}
      <section className="panel-gradient shrink-0 p-3" aria-label="Your Stats">
        <h2 className="mb-1.5 flex items-center gap-1.5 text-[15px] font-bold text-gold">
          <Star size={15} strokeWidth={2} aria-hidden />
          Your Stats <span className="text-[12px] font-semibold text-ink-3">(Today)</span>
        </h2>
        <dl className="divide-y divide-line-subtle">
          {stats.map((stat) => {
            const accent = accentClass(stat.accent);
            return (
              <div key={stat.key} className="flex items-center gap-2.5 py-[4px]">
                <span className={`flex h-[24px] w-[24px] shrink-0 items-center justify-center rounded-[4px] ${accent.tint}`}>
                  <Glyph name={stat.icon} size={13} className={accent.text} />
                </span>
                <dt className="flex-1 text-[12.5px] text-ink-2">{stat.label}</dt>
                <dd className="tabular max-w-[62%] truncate text-right text-[12.5px] font-semibold text-ink" title={stat.value}>
                  {stat.value}
                </dd>
              </div>
            );
          })}
        </dl>
      </section>

      {/* Recent activity */}
      <section className="panel-gradient shrink-0 p-3" aria-label="Recent Activity">
        <h2 className="mb-2 flex items-center gap-1.5 text-[15px] font-bold text-gold">
          <Clock size={15} strokeWidth={2} aria-hidden />
          Recent Activity
        </h2>
        {shownActivity.length === 0 ? (
          <p className="text-[12px] text-ink-2">Nothing has happened yet.</p>
        ) : (
          <ul className="space-y-1.5">
            {shownActivity.map((item) => {
              const accent = accentClass(item.accent);
              return (
                <li key={item.id} className="flex items-start gap-2.5">
                  <span className={`mt-0.5 flex h-[28px] w-[28px] shrink-0 items-center justify-center rounded-[5px] ${accent.tint}`}>
                    <Glyph name={item.icon} className={accent.text} />
                  </span>
                  <div className="min-w-0 flex-1">
                    <div className="flex items-baseline gap-2">
                      <span className="truncate text-[12.5px] font-semibold leading-[16px] text-ink">{item.title}</span>
                      <span className="ml-auto shrink-0 text-[10.5px] text-ink-3">{item.timeLabel}</span>
                    </div>
                    <p className="line-clamp-1 text-[11px] leading-[15px] text-ink-2" title={item.detail}>
                      {item.detail}
                    </p>
                  </div>
                </li>
              );
            })}
          </ul>
        )}
      </section>

      {/* Global chat */}
      <section className="panel-gradient shrink-0 p-3" aria-label="Global Chat">
        <div className="mb-1.5 flex items-center gap-2">
          <MessageCircle size={15} strokeWidth={2} className="text-gold" aria-hidden />
          <h2 className="text-[15px] font-bold text-gold">Global Chat</h2>
          <span className="ml-auto flex items-center gap-1.5 text-[11px] text-ink-2">
            <span className="h-1.5 w-1.5 rounded-full bg-ink-3" aria-hidden />
            {chat.statusLabel}
          </span>
        </div>
        {chat.connected ? null : (
          <div className="rounded-[5px] border border-dashed border-line-strong bg-inset/60 px-3 py-2.5 text-center">
            <MessageCircle size={18} strokeWidth={1.5} className="mx-auto text-ink-3" aria-hidden />
            <p className="mt-1 text-[12.5px] font-semibold text-ink">{chat.message}</p>
            <p className="mt-0.5 text-[11px] leading-[15px] text-ink-3">{chat.hint}</p>
          </div>
        )}
        <div className="mt-1.5 flex items-center gap-2">
          <input
            type="text"
            disabled
            value=""
            readOnly
            placeholder={chat.message}
            aria-label="Chat message"
            className="h-[28px] min-w-0 flex-1 rounded-[5px] border border-line bg-inset px-2.5 text-[12px] text-ink-2 placeholder:text-ink-3 disabled:cursor-not-allowed"
          />
          <button
            type="button"
            className="btn btn-secondary h-[28px] w-[34px] px-0"
            disabled
            aria-label="Send chat message"
            title={chat.message}
          >
            <Send size={14} strokeWidth={1.75} aria-hidden />
          </button>
        </div>
      </section>
    </aside>
  );
}

/** The dashboard screen: top nav, resource bar, left / centre / right columns. */
export function Dashboard({ view, load, onNotice }: DashboardProps) {
  return (
    <div className="grid min-h-0 flex-1 grid-cols-[264px_minmax(0,1fr)_308px] gap-[10px] overflow-hidden p-[10px] 2xl:grid-cols-[280px_minmax(0,1fr)_320px]">
      <LeftColumn view={view} load={load} onNotice={onNotice} />
      <CenterColumn view={view} load={load} onNotice={onNotice} />
      <RightColumn view={view} onNotice={onNotice} />
    </div>
  );
}
