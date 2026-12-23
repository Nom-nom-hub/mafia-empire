import {
  ArrowLeft,
  Briefcase,
  CheckCircle2,
  CircleAlert,
  RefreshCw,
  Star,
  UserPlus,
  Users,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Navigate, useNavigate } from "react-router-dom";

import {
  assignHelper,
  crew as fetchCrew,
  dismissHelper,
  hireHelper,
  trainHelper,
  trainSkill,
  type AssignmentOptionView,
  type CrewActionResult,
  type CrewNotice,
  type CrewScreen,
  type HelperView,
  type SkillCardView,
} from "../../lib/ipc";
import { DashboardTopNav } from "./DashboardTopNav";
import { ResourceStrip } from "./ResourceStrip";
import { useNotice } from "./useNotice";

type Phase = "loading" | "ready" | "error";

type ReadyScreen = Extract<CrewScreen, { kind: "ready" }>;

function StatTile({
  label,
  value,
  valueClass,
  hint,
}: {
  label: string;
  value: string;
  valueClass?: string;
  hint?: string;
}) {
  return (
    <div className="min-w-0 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2" title={hint}>
      <div className="label-caps truncate text-[9.5px] text-ink-3">{label}</div>
      <div className={`tabular mt-0.5 truncate text-[12.5px] font-bold leading-[17px] ${valueClass ?? "text-ink"}`}>
        {value}
      </div>
    </div>
  );
}

function RankPips({ pips }: { pips: boolean[] }) {
  return (
    <span className="flex items-center gap-1" aria-label={`Rank ${pips.filter(Boolean).length} of ${pips.length}`}>
      {pips.map((filled, index) => (
        <span
          key={index}
          className={`h-[7px] w-[14px] rounded-[2px] border ${
            filled ? "border-gold bg-gold" : "border-line-strong bg-inset"
          }`}
          aria-hidden
        />
      ))}
    </span>
  );
}

function RequirementLine({ met, label }: { met: boolean; label: string }) {
  return (
    <li className="flex items-start gap-1.5 text-[11px] leading-[15px]">
      <span
        className={`mt-[5px] h-1.5 w-1.5 shrink-0 rounded-full ${met ? "bg-cash" : "bg-crimson-bright"}`}
        aria-hidden
      />
      <span className={met ? "text-ink-2" : "text-crimson-text"}>{label}</span>
    </li>
  );
}

function SkillCard({
  skill,
  busyKey,
  onTrain,
}: {
  skill: SkillCardView;
  busyKey: string | null;
  onTrain: () => void;
}) {
  const busy = busyKey === `skill-${skill.id}`;
  return (
    <section className="panel shrink-0 p-3.5" aria-label={`Skill: ${skill.name}`}>
      <div className="flex items-start gap-3">
        <div className="flex h-[44px] w-[44px] shrink-0 items-center justify-center rounded-[5px] border border-line bg-inset">
          <Star size={20} strokeWidth={1.75} className="text-gold" aria-hidden />
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
            <h3 className="text-[15px] font-bold leading-[20px] text-ink">{skill.name}</h3>
            <span className="pill pill-gold">{skill.treeLabel}</span>
            <span className="pill pill-neutral">{skill.unlockRankLabel}</span>
            {skill.usedBy.length > 0 ? (
              <span className="pill pill-neutral">Used by {skill.usedBy.join(", ")}</span>
            ) : (
              <span className="pill pill-neutral">No job uses it yet</span>
            )}
          </div>
          <p className="mt-0.5 text-[12px] leading-[17px] text-ink-2">{skill.description}</p>
          <div className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1.5">
            <RankPips pips={skill.rankPips} />
            <span className="tabular text-[12px] font-semibold text-ink">
              Rank {skill.rank} / {skill.maxRank}
            </span>
            <span className="tabular text-[11.5px] text-cash">{skill.bonusPerRankDisplay}</span>
            <span className="text-[11.5px] text-ink-3">{skill.bonusNowDisplay}</span>
          </div>
        </div>
        <div className="flex w-[190px] shrink-0 flex-col items-stretch justify-center gap-1">
          <button
            type="button"
            className={skill.canTrain ? "btn btn-gold h-[32px] w-full text-[12px] font-bold" : "btn btn-secondary h-[32px] w-full text-[12px]"}
            disabled={!skill.canTrain || busy}
            title={skill.canTrain ? `${skill.trainLabel}${skill.trainCostDisplay ? ` (${skill.trainCostDisplay})` : ""}` : (skill.blockedReason ?? skill.trainLabel)}
            onClick={onTrain}
          >
            {busy ? (
              <>
                <RefreshCw size={13} className="animate-spin" aria-hidden />
                Training…
              </>
            ) : (
              skill.trainLabel
            )}
          </button>
          <div className="text-center text-[10.5px] leading-[14px] text-ink-3">
            {skill.trainCostDisplay ?? "No further ranks"}
          </div>
          {skill.blockedReason ? (
            <div className="text-center text-[10.5px] leading-[14px] text-ink-3">{skill.blockedReason}</div>
          ) : null}
        </div>
      </div>
    </section>
  );
}

function HelperCard({
  helper,
  assignments,
  busyKey,
  onTrain,
  onAssign,
  onUnassign,
  onDismiss,
}: {
  helper: HelperView;
  assignments: AssignmentOptionView[];
  busyKey: string | null;
  onTrain: () => void;
  onAssign: (crimeId: string) => void;
  onUnassign: () => void;
  onDismiss: () => void;
}) {
  const [confirming, setConfirming] = useState(false);
  const training = busyKey === `train-${helper.id}`;
  const dismissing = busyKey === `dismiss-${helper.id}`;
  const assigned = helper.assignedCrime !== null;
  return (
    <section className="panel shrink-0 p-3.5" aria-label={`Helper: ${helper.name}`}>
      <div className="flex items-start gap-3">
        <div className="flex h-[52px] w-[52px] shrink-0 items-center justify-center rounded-full border border-line bg-inset">
          <Users size={22} strokeWidth={1.75} className="text-gold" aria-hidden />
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
            <h3 className="text-[15px] font-bold leading-[20px] text-ink">{helper.name}</h3>
            <span className="pill pill-gold">{helper.role}</span>
            <span className="pill pill-neutral">{helper.skillName}</span>
            {helper.assignedLabel ? (
              <span className="pill pill-active">On {helper.assignedLabel}</span>
            ) : (
              <span className="pill pill-neutral">Unassigned</span>
            )}
          </div>
          <div className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1.5">
            <RankPips pips={helper.rankPips} />
            <span className="tabular text-[12px] font-semibold text-ink">
              {helper.skillName} rank {helper.skillRank} / {helper.maxRank}
            </span>
            <span className="tabular text-[11.5px] text-cash">{helper.bonusDisplay}</span>
          </div>
          <div className="mt-2 flex flex-wrap items-center justify-between gap-x-3 gap-y-1 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-1.5">
            <span className="label-caps text-[9.5px] text-ink-3">Trains on the job</span>
            <span className="tabular text-[11px] text-ink-2">{helper.trainingDisplay}</span>
          </div>
          <div className="mt-1.5 flex flex-wrap items-center justify-between gap-x-3 gap-y-1 text-[11px] text-ink-2">
            <span>
              Daily wage <span className="tabular font-semibold text-gold">{helper.wageDisplay}</span> — charged from
              your wallet at each day boundary.
            </span>
          </div>
            <div className="h-[5px] w-full overflow-hidden rounded-full bg-ink-3/25" aria-hidden>
              <div
                className="h-full rounded-full bg-gold"
                style={{ width: `${Math.max(0, Math.min(100, helper.trainingProgressBps / 100))}%` }}
              />
            </div>
        </div>
        <div className="flex w-[190px] shrink-0 flex-col items-stretch justify-center gap-1">
          <button
            type="button"
            className={helper.canTrain ? "btn btn-gold h-[32px] w-full text-[12px] font-bold" : "btn btn-secondary h-[32px] w-full text-[12px]"}
            disabled={!helper.canTrain || training}
            title={helper.canTrain ? `Train ${helper.name} to rank ${helper.nextRank} with pay` : (helper.blockedReason ?? helper.trainLabel)}
            onClick={onTrain}
          >
            {training ? (
              <>
                <RefreshCw size={13} className="animate-spin" aria-hidden />
                Training…
              </>
            ) : (
              helper.trainLabel
            )}
          </button>
          <div className="text-center text-[10.5px] leading-[14px] text-ink-3">
            {helper.trainCostDisplay ?? "No further ranks"}
          </div>
          {helper.blockedReason ? (
            <div className="text-center text-[10.5px] leading-[14px] text-ink-3">{helper.blockedReason}</div>
          ) : null}
        </div>
      </div>

      <div className="mt-3 flex flex-wrap items-center gap-2 border-t border-line-subtle pt-2.5">
        <span className="label-caps text-[9.5px] text-ink-3">Job assignment</span>
        {assigned ? (
          <button
            type="button"
            className="btn btn-secondary h-[30px] px-3 text-[11.5px]"
            disabled={busyKey === `unassign-${helper.id}`}
            onClick={onUnassign}
          >
            Unassign from {helper.assignedLabel}
          </button>
        ) : assignments.length === 0 ? (
          <span className="text-[11.5px] text-ink-3">No job needs a helper yet.</span>
        ) : (
          assignments.map((option) => {
            const key = `assign-${helper.id}-${option.crimeId}`;
            const full = option.openSlots === 0;
            return (
              <button
                key={option.crimeId}
                type="button"
                className={full ? "btn btn-secondary h-[30px] px-3 text-[11.5px]" : "btn btn-primary h-[30px] px-3 text-[11.5px]"}
                disabled={full || busyKey === key}
                title={
                  full
                    ? `All ${option.helperSlots} helper slots for ${option.name} are full`
                    : `Assign ${helper.name} to ${option.name} (${option.assignedCount} of ${option.helperSlots} slots filled, ${option.helpersNeeded} needed)`
                }
                onClick={() => onAssign(option.crimeId)}
              >
                {busyKey === key ? "Assigning…" : `Assign to ${option.name}`}
              </button>
            );
          })
        )}
      </div>

      <div className="mt-2.5 flex flex-wrap items-center justify-between gap-2 border-t border-line-subtle pt-2.5">
        <span className="text-[11px] leading-[15px] text-ink-3">
          Dismissing stops the {helper.wageDisplay} wage at once. Wages already paid are not refunded.
        </span>
        {confirming ? (
          <span className="flex flex-wrap items-center gap-2">
            <span className="text-[11.5px] font-semibold text-crimson-text">Dismiss {helper.name}?</span>
            <button
              type="button"
              className="btn btn-primary h-[30px] px-3 text-[11.5px]"
              disabled={dismissing}
              onClick={() => {
                setConfirming(false);
                onDismiss();
              }}
            >
              {dismissing ? "Dismissing…" : "Confirm dismiss"}
            </button>
            <button
              type="button"
              className="btn btn-secondary h-[30px] px-3 text-[11.5px]"
              disabled={dismissing}
              onClick={() => setConfirming(false)}
            >
              Cancel
            </button>
          </span>
        ) : (
          <button
            type="button"
            className="btn btn-secondary h-[30px] px-3 text-[11.5px]"
            disabled={dismissing}
            title={`Dismiss ${helper.name}; the ${helper.wageDisplay} wage stops`}
            onClick={() => setConfirming(true)}
          >
            {dismissing ? "Dismissing…" : "Dismiss"}
          </button>
        )}
      </div>
    </section>
  );
}

/** Crew screen: helper roster, character skills and job assignments. */
export function CrewPage() {
  const navigate = useNavigate();
  const [notice, setNotice] = useNotice();
  const [phase, setPhase] = useState<Phase>("loading");
  const [ready, setReady] = useState<ReadyScreen | null>(null);
  const [needsWorld, setNeedsWorld] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [crewNotice, setCrewNotice] = useState<CrewNotice | null>(null);
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    fetchCrew()
      .then((screen) => {
        if (cancelled) {
          return;
        }
        if (screen.kind === "needsWorld") {
          setNeedsWorld(true);
          setPhase("ready");
          return;
        }
        setReady(screen);
        setError(null);
        setPhase("ready");
      })
      .catch((cause: unknown) => {
        if (cancelled) {
          return;
        }
        setError(cause instanceof Error ? cause.message : String(cause));
        setPhase("error");
      });
    return () => {
      cancelled = true;
    };
  }, [attempt]);

  const retry = useCallback(() => {
    setError(null);
    setReady(null);
    setPhase("loading");
    setAttempt((count) => count + 1);
  }, []);

  const runAction = useCallback((key: string, call: () => Promise<CrewActionResult>) => {
    setBusyKey(key);
    setActionError(null);
    call()
      .then((result) => {
        if (result.screen.kind === "ready") {
          setReady(result.screen);
        }
        setCrewNotice(result.notice);
      })
      .catch((cause: unknown) => {
        setActionError(cause instanceof Error ? cause.message : String(cause));
      })
      .finally(() => setBusyKey(null));
  }, []);

  if (needsWorld) {
    return <Navigate to="/" replace />;
  }

  if (phase === "loading") {
    return (
      <div className="flex h-full items-center justify-center bg-void" role="status" aria-live="polite">
        <div className="flex flex-col items-center gap-2.5">
          <RefreshCw size={22} className="animate-spin text-gold" aria-hidden />
          <span className="text-[13px] text-ink-2">Calling the crew together…</span>
        </div>
      </div>
    );
  }

  if (phase === "error" && error) {
    return (
      <div className="flex h-full items-center justify-center bg-void px-6">
        <div className="panel w-full max-w-[560px] p-5" role="alert">
          <div className="flex items-start gap-3">
            <CircleAlert size={20} className="mt-0.5 shrink-0 text-crimson-bright" aria-hidden />
            <div>
              <h1 className="text-[16px] font-bold text-ink">We could not open your crew</h1>
              <p className="mt-1.5 text-[12.5px] leading-[18px] text-ink-2">{error}</p>
              <button type="button" className="btn btn-secondary mt-3.5" onClick={retry}>
                <RefreshCw size={14} strokeWidth={2} aria-hidden />
                Try again
              </button>
            </div>
          </div>
        </div>
      </div>
    );
  }

  if (!ready) {
    return null;
  }

  const { dashboard, load, crew } = ready;

  return (
    <div className="flex h-full min-w-0 flex-col overflow-hidden bg-void">
      <DashboardTopNav view={dashboard} activeTab="crew" onNotice={setNotice} />
      <ResourceStrip view={dashboard} onNotice={setNotice} />

      <div className="grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_292px] gap-[10px] overflow-hidden p-[10px] 2xl:grid-cols-[minmax(0,1fr)_320px]">
        <main className="flex min-h-0 min-w-0 flex-col gap-[10px] overflow-y-auto pr-0.5" aria-label="Crew">
          <section className="panel shrink-0 p-3.5" aria-label="Crew overview">
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div className="min-w-0">
                <h1 className="flex items-center gap-2 text-[20px] font-bold leading-[26px] text-gold-bright">
                  <Users size={20} strokeWidth={2} className="text-crimson-bright" aria-hidden />
                  Crew &amp; Skills
                </h1>
                <p className="mt-1 text-[12.5px] leading-[18px] text-ink-2">{crew.summary}</p>
              </div>
              <span className="pill pill-neutral">Day {dashboard.world.day.toLocaleString("en-US")}</span>
            </div>
            <div className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-4">
              <StatTile label="Helpers" value={String(crew.helperCount)} hint="Hired crew helpers" />
              <StatTile label="Assigned" value={String(crew.assignedCount)} valueClass={crew.assignedCount > 0 ? "text-cash" : "text-ink"} hint="Helpers working a job" />
              <StatTile
                label="Daily wages"
                value={crew.dailyWagesDisplay}
                valueClass={crew.dailyWagesCents > 0 ? "text-gold" : "text-ink"}
                hint="Charged from the wallet through the ledger at each day boundary (00:00 UTC)"
              />
              <StatTile label="Wallet" value={crew.walletDisplay} valueClass="text-cash" hint="Hires, training and daily wages pay from the wallet through the ledger" />
            </div>
            {load.offlineCapped && load.catchUpLabel ? (
              <div
                className="mt-3 flex items-start gap-2 rounded-[5px] border border-gold-line bg-[rgba(210,165,72,0.10)] px-3 py-2 text-[12px] leading-[17px] text-gold-bright"
                role="status"
              >
                <CircleAlert size={15} className="mt-0.5 shrink-0" aria-hidden />
                <span>{load.catchUpLabel}</span>
              </div>
            ) : null}
          </section>

          {crewNotice ? (
            <section
              className="panel shrink-0 border-l-[3px] border-l-cash p-3.5"
              role="status"
              aria-label="Crew action result"
            >
              <div className="flex items-start gap-2.5">
                <CheckCircle2 size={19} strokeWidth={2} className="mt-0.5 shrink-0 text-cash" aria-hidden />
                <div className="min-w-0 flex-1">
                  <div className="text-[15px] font-bold leading-[20px] text-cash">{crewNotice.title}</div>
                  <p className="mt-0.5 text-[12.5px] leading-[18px] text-ink-2">{crewNotice.message}</p>
                  {crewNotice.ledgerTxId ? (
                    <div className="tabular mt-1.5 text-[11px] text-ink-3">
                      Ledger entry {crewNotice.ledgerTxId} · {crewNotice.ledgerMemo}
                    </div>
                  ) : null}
                </div>
                <button
                  type="button"
                  className="btn btn-secondary h-[28px] px-2.5 text-[11px]"
                  onClick={() => setCrewNotice(null)}
                >
                  Dismiss
                </button>
              </div>
            </section>
          ) : null}

          {actionError ? (
            <div
              className="flex items-start gap-2 rounded-[6px] border border-[rgba(224,36,58,0.6)] bg-[rgba(224,36,58,0.12)] px-3 py-2 text-[12px] leading-[17px] text-crimson-text"
              role="alert"
            >
              <CircleAlert size={15} className="mt-0.5 shrink-0" aria-hidden />
              <span>{actionError}</span>
            </div>
          ) : null}

          <div className="flex items-center gap-2">
            <h2 className="flex items-center gap-1.5 text-[15px] font-bold text-gold">
              <Star size={16} strokeWidth={2} aria-hidden />
              Your Skills
            </h2>
            <span className="text-[11.5px] text-ink-3">Training pays from the wallet through the ledger</span>
          </div>
          {crew.skills.map((skill) => (
            <SkillCard
              key={skill.id}
              skill={skill}
              busyKey={busyKey}
              onTrain={() => runAction(`skill-${skill.id}`, () => trainSkill({ skillId: skill.id }))}
            />
          ))}

          <div className="mt-1 flex items-center gap-2">
            <h2 className="flex items-center gap-1.5 text-[15px] font-bold text-gold">
              <Users size={16} strokeWidth={2} aria-hidden />
              Helper Roster
            </h2>
            <span className="text-[11.5px] text-ink-3">
              {crew.helperCount} {crew.helperCount === 1 ? "helper" : "helpers"} · {crew.assignedCount} assigned
            </span>
          </div>
          {crew.helpers.length === 0 ? (
            <section
              className="rounded-[6px] border border-dashed border-line-strong bg-inset/50 px-4 py-5 text-center"
              aria-label="No helpers"
            >
              <Users size={22} strokeWidth={1.5} className="mx-auto text-ink-3" aria-hidden />
              <p className="mt-1.5 text-[13px] font-semibold text-ink">You have no helpers yet.</p>
              <p className="mt-0.5 text-[11.5px] leading-[16px] text-ink-3">
                Hire a helper below, then assign them to a job that needs crew. Dock Shakedown needs one
                helper and Intimidation rank 1.
              </p>
            </section>
          ) : (
            crew.helpers.map((helper) => (
              <HelperCard
                key={helper.id}
                helper={helper}
                assignments={crew.assignments}
                busyKey={busyKey}
                onTrain={() => runAction(`train-${helper.id}`, () => trainHelper({ helperId: helper.id }))}
                onAssign={(crimeId) =>
                  runAction(`assign-${helper.id}-${crimeId}`, () => assignHelper({ helperId: helper.id, crimeId }))
                }
                onUnassign={() =>
                  runAction(`unassign-${helper.id}`, () => assignHelper({ helperId: helper.id, crimeId: null }))
                }
                onDismiss={() =>
                  runAction(`dismiss-${helper.id}`, () => dismissHelper({ helperId: helper.id }))
                }
              />
            ))
          )}

          <div className="mt-1 flex items-center gap-2">
            <h2 className="flex items-center gap-1.5 text-[15px] font-bold text-gold">
              <Briefcase size={16} strokeWidth={2} aria-hidden />
              Job Assignments
            </h2>
            <span className="text-[11.5px] text-ink-3">Jobs that need helpers</span>
          </div>
          <section className="panel shrink-0 p-3.5" aria-label="Job assignments">
            {crew.assignments.length === 0 ? (
              <p className="text-[12.5px] text-ink-2">No job needs a helper yet.</p>
            ) : (
              <ul className="space-y-2">
                {crew.assignments.map((option) => (
                  <li key={option.crimeId} className="flex flex-wrap items-center gap-x-2 gap-y-1">
                    <span className="text-[13px] font-semibold text-ink">{option.name}</span>
                    <span className="pill pill-neutral">
                      Needs {option.helpersNeeded} · {option.assignedCount} of {option.helperSlots} slots filled
                    </span>
                    <span className="text-[11.5px] text-ink-3">
                      {option.assignedNames.length > 0
                        ? `Assigned: ${option.assignedNames.join(", ")}`
                        : "No helper assigned yet"}
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </section>

          <div className="mt-1 flex items-center gap-2">
            <h2 className="flex items-center gap-1.5 text-[15px] font-bold text-gold">
              <UserPlus size={16} strokeWidth={2} aria-hidden />
              Hire a Helper
            </h2>
            <span className="text-[11.5px] text-ink-3">The hire fee leaves your wallet through the ledger</span>
          </div>
          <div className="grid grid-cols-1 gap-[10px] lg:grid-cols-2">
            {crew.recruit.map((def) => {
              const key = `hire-${def.id}`;
              const busy = busyKey === key;
              return (
                <section key={def.id} className="panel shrink-0 p-3.5" aria-label={`Hire: ${def.role}`}>
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
                        <h3 className="text-[14.5px] font-bold leading-[20px] text-ink">{def.role}</h3>
                        <span className="pill pill-neutral">{def.skillName} rank 1</span>
                        <span className="pill pill-gold">{def.wageDisplay}</span>
                      </div>
                      <p className="mt-0.5 text-[12px] leading-[17px] text-ink-2">{def.description}</p>
                    </div>
                  </div>
                  <div className="mt-2.5 flex items-center justify-between gap-3">
                    <span className="tabular text-[14px] font-bold text-gold">{def.hireCostDisplay}</span>
                    <button
                      type="button"
                      className={def.canHire ? "btn btn-gold h-[32px] px-3 text-[12px] font-bold" : "btn btn-secondary h-[32px] px-3 text-[12px]"}
                      disabled={!def.canHire || busy}
                      title={def.canHire ? `${def.hireLabel} for ${def.hireCostDisplay}` : (def.blockedReason ?? def.hireLabel)}
                      onClick={() => runAction(key, () => hireHelper({ helperDefId: def.id }))}
                    >
                      {busy ? (
                        <>
                          <RefreshCw size={13} className="animate-spin" aria-hidden />
                          Hiring…
                        </>
                      ) : (
                        def.hireLabel
                      )}
                    </button>
                  </div>
                  {def.blockedReason ? (
                    <p className="mt-1.5 text-[10.5px] leading-[14px] text-ink-3">{def.blockedReason}</p>
                  ) : null}
                </section>
              );
            })}
          </div>
        </main>

        <aside className="flex min-h-0 flex-col gap-[8px] overflow-y-auto pr-0.5" aria-label="How crew works">
          <section className="panel-gradient shrink-0 p-3" aria-label="How crew works">
            <h2 className="mb-1.5 text-[15px] font-bold text-gold">How Crew Works</h2>
            <ul className="space-y-1.5 text-[11.5px] leading-[16px] text-ink-2">
              <li>
                <span className="font-semibold text-ink">Hire.</span> A helper joins for a one-time fee that
                leaves your wallet as a balanced ledger posting. Helpers count as crew members.
              </li>
              <li>
                <span className="font-semibold text-ink">Train over time.</span> {crew.trainNote}
              </li>
              <li>
                <span className="font-semibold text-ink">Train with pay.</span> A paid rank is posted through
                the ledger at once and resets the training clock.
              </li>
              <li>
                <span className="font-semibold text-ink">Assign.</span> Jobs that need crew only open when
                enough helpers are assigned to that job. Assigned helpers add their skill rank to the job
                success chance.
              </li>
              <li>
                <span className="font-semibold text-ink">Wage.</span> Every helper takes a daily wage from your
                wallet at each day boundary (00:00 UTC) through the ledger. If the wallet cannot cover the full
                wage, the helper pays what is left and leaves the crew.
              </li>
              <li>
                <span className="font-semibold text-ink">Dismiss.</span> Dismiss a helper to drop them from the
                roster and stop the wage. Wages already paid are not refunded.
              </li>
            </ul>
          </section>

          <section className="panel-gradient shrink-0 p-3" aria-label="Skill rules">
            <h2 className="mb-1.5 text-[15px] font-bold text-gold">Skills &amp; Jobs</h2>
            <p className="text-[11.5px] leading-[16px] text-ink-2">
              A job that lists a skill needs rank 1 of that skill. Each rank adds success chance on the jobs
              that use it. A job that lists crew needs that many helpers assigned to it.
            </p>
            <ul className="mt-2 space-y-1.5">
              <RequirementLine met label="Dock Shakedown: Intimidation rank 1, one helper assigned, rank Associate or higher." />
              <RequirementLine met label="Wire Transfer Scam: rank Runner or higher and $500.00 upfront." />
            </ul>
          </section>

          <button
            type="button"
            className="btn btn-secondary h-[32px] w-full shrink-0 text-[12px]"
            onClick={() => navigate("/crimes")}
          >
            <Briefcase size={14} strokeWidth={2} aria-hidden />
            Open Start a Job
          </button>
          <button
            type="button"
            className="btn btn-secondary h-[32px] w-full shrink-0 text-[12px]"
            onClick={() => navigate("/")}
          >
            <ArrowLeft size={14} strokeWidth={2} aria-hidden />
            Back to Dashboard
          </button>
        </aside>
      </div>

      {notice ? (
        <div
          className="panel fixed bottom-4 right-4 z-40 max-w-[360px] px-3.5 py-2.5 text-[12px] leading-[17px] text-ink shadow-lg"
          role="status"
        >
          {notice}
        </div>
      ) : null}
    </div>
  );
}
