import {
  ArrowLeft,
  Check,
  CheckCircle2,
  CircleAlert,
  CircleDollarSign,
  Crosshair,
  Flame,
  RefreshCw,
  ShieldAlert,
  X,
  XCircle,
  Zap,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Navigate, useNavigate } from "react-router-dom";

import {
  jobs as fetchJobs,
  startJob,
  type DashboardView,
  type JobOutcomeView,
  type JobsView,
  type JobView,
  type LoadInfo,
} from "../../lib/ipc";
import { DashboardTopNav } from "./DashboardTopNav";
import { ResourceStrip } from "./ResourceStrip";
import { useNotice } from "./useNotice";

type Phase = "loading" | "ready" | "error";

interface ReadyState {
  dashboard: DashboardView;
  load: LoadInfo;
  jobs: JobsView;
}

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

function OutcomePanel({ outcome, onDismiss }: { outcome: JobOutcomeView; onDismiss: () => void }) {
  const success = outcome.success;
  const arrested = outcome.arrested;
  const border = success
    ? "border-l-cash"
    : arrested
      ? "border-l-police"
      : "border-l-crimson-bright";
  const headColor = success ? "text-cash" : arrested ? "text-police" : "text-crimson-text";
  const Icon = success ? CheckCircle2 : arrested ? ShieldAlert : XCircle;
  return (
    <section
      className={`panel shrink-0 border-l-[3px] p-3.5 ${border}`}
      role="status"
      aria-label="Job outcome"
    >
      <div className="flex items-start gap-2.5">
        <Icon size={20} strokeWidth={2} className={`mt-0.5 shrink-0 ${headColor}`} aria-hidden />
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
            <h2 className={`text-[16px] font-bold leading-[21px] ${headColor}`}>{outcome.headline}</h2>
            <span className="text-[13px] font-semibold text-ink">
              {outcome.title} · {outcome.districtName}
            </span>
            {outcome.rankUp ? (
              <span className="pill pill-gold">Rank up: {outcome.rankUp}</span>
            ) : null}
          </div>
          <p className="mt-1 text-[12.5px] leading-[18px] text-ink-2">{outcome.detail}</p>
        </div>
        <button type="button" className="icon-btn h-7 w-7 shrink-0" aria-label="Dismiss outcome" onClick={onDismiss}>
          <X size={14} strokeWidth={2} aria-hidden />
        </button>
      </div>

      <div className="mt-3 grid grid-cols-2 gap-x-3 gap-y-1.5 rounded-[5px] border border-line-subtle bg-inset/60 px-3 py-2.5 sm:grid-cols-3">
        <div className="min-w-0">
          <div className="label-caps text-[9.5px] text-ink-3">Cash move</div>
          <div
            className={`tabular mt-0.5 text-[13px] font-bold ${
              outcome.cashDeltaCents > 0
                ? "text-cash"
                : outcome.cashDeltaCents < 0
                  ? "text-crimson-text"
                  : "text-ink"
            }`}
          >
            {outcome.cashDeltaDisplay}
          </div>
          <div className="tabular truncate text-[10.5px] text-ink-3" title={`${outcome.cashBeforeDisplay} → ${outcome.cashAfterDisplay}`}>
            {outcome.cashBeforeDisplay} → {outcome.cashAfterDisplay}
          </div>
        </div>
        <div className="min-w-0">
          <div className="label-caps text-[9.5px] text-ink-3">Ledger posting</div>
          <div className="tabular mt-0.5 truncate text-[12px] font-semibold text-ink" title={outcome.ledgerTxId ?? "No money moved"}>
            {outcome.ledgerTxId ?? "No money moved"}
          </div>
          <div className="truncate text-[10.5px] text-ink-3" title={outcome.ledgerMemo ?? undefined}>
            {outcome.ledgerMemo ?? "No ledger entry needed"}
          </div>
        </div>
        <div className="min-w-0">
          <div className="label-caps text-[9.5px] text-ink-3">Heat</div>
          <div className="tabular mt-0.5 text-[13px] font-bold text-police">
            +{outcome.heatAdded} → {outcome.heatAfter}
          </div>
          <div className="text-[10.5px] text-ink-3">Wanted level {outcome.wantedLevelAfter}</div>
        </div>
        <div className="min-w-0">
          <div className="label-caps text-[9.5px] text-ink-3">XP</div>
          <div className="tabular mt-0.5 text-[13px] font-bold text-ink">
            +{outcome.xpGained} → {outcome.xpAfter}
          </div>
          <div className="text-[10.5px] text-ink-3">{outcome.rankAfter}</div>
        </div>
        <div className="min-w-0">
          <div className="label-caps text-[9.5px] text-ink-3">Roll</div>
          <div className="tabular mt-0.5 text-[12px] font-semibold text-ink">
            {outcome.roll.toLocaleString("en-US")} / 10,000
          </div>
          <div className="text-[10.5px] text-ink-3">
            {(outcome.chanceBps / 100).toFixed(1)}% success chance
          </div>
        </div>
        <div className="min-w-0">
          <div className="label-caps text-[9.5px] text-ink-3">Notification</div>
          <div className="mt-0.5 line-clamp-2 text-[12px] font-semibold leading-[16px] text-ink" title={outcome.notificationTitle ?? undefined}>
            {outcome.notificationTitle ?? "None"}
          </div>
          {outcome.jailDisplay ? (
            <div className="text-[10.5px] text-police">In jail for {outcome.jailDisplay}</div>
          ) : null}
        </div>
      </div>
    </section>
  );
}

function JobCard({
  job,
  busy,
  districtChoice,
  onDistrict,
  onStart,
}: {
  job: JobView;
  busy: boolean;
  districtChoice: string | undefined;
  onDistrict: (districtId: string) => void;
  onStart: () => void;
}) {
  const selectedDistrict =
    job.districts.find((d) => d.id === districtChoice)?.id ??
    job.districts.find((d) => d.selected)?.id ??
    job.districts[0]?.id;
  const selectedName = job.districts.find((d) => d.id === selectedDistrict)?.name ?? "";
  const riskClass =
    job.riskLevel === "high" ? "text-crimson-text" : job.riskLevel === "medium" ? "text-gold" : "text-ink";

  return (
    <section className="panel shrink-0 p-3.5" aria-label={`Job: ${job.name}`}>
      <div className="flex items-start gap-3">
        <div className="flex h-[42px] w-[42px] shrink-0 items-center justify-center rounded-[5px] border border-line bg-inset">
          <Crosshair
            size={20}
            strokeWidth={1.75}
            className={job.available ? "text-crimson-bright" : "text-ink-3"}
            aria-hidden
          />
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
            <h3 className="text-[15px] font-bold leading-[20px] text-ink">{job.name}</h3>
            <span className="pill pill-gold">{job.tierLabel}</span>
            <span className="pill pill-neutral">{job.categoryLabel}</span>
            <span className={job.available ? "pill pill-active" : "pill pill-neutral"}>
              {job.available ? "Open" : "Locked"}
            </span>
          </div>
          <p className="mt-0.5 text-[12px] leading-[17px] text-ink-2">{job.description}</p>
        </div>
      </div>

      <div className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-5">
        <StatTile
          label="Success chance"
          value={job.successDisplay}
          valueClass="text-cash"
          hint={`${job.primaryAttributeLabel} ${job.difficulty} difficulty · heat penalty applied`}
        />
        <StatTile
          label="Payout range"
          value={job.payoutRangeDisplay}
          valueClass="text-gold"
          hint="Reward range rolled by the rules engine on success"
        />
        <StatTile label="Arrest risk" value={job.riskLabel} valueClass={riskClass} hint="Chance of arrest if the job fails" />
        <StatTile label="Heat" value={`+${job.heatGain} on success`} valueClass="text-police" hint={`Half on failure (+${Math.floor(job.heatGain / 2)})`} />
        <StatTile label="XP" value={`+${job.xpReward} XP`} hint="XP on success" />
      </div>

      <div className="mt-3 flex flex-wrap items-end justify-between gap-3">
        <ul className="min-w-0 flex-1 space-y-1" aria-label={`Requirements for ${job.name}`}>
          {job.requirements.map((req) => (
            <li key={req.key} className="flex items-start gap-1.5 text-[11.5px] leading-[16px]">
              {req.met ? (
                <Check size={13} strokeWidth={2.25} className="mt-0.5 shrink-0 text-cash" aria-hidden />
              ) : (
                <X size={13} strokeWidth={2.25} className="mt-0.5 shrink-0 text-crimson-bright" aria-hidden />
              )}
              <span className={req.met ? "text-ink-2" : "font-semibold text-crimson-text"}>{req.label}</span>
            </li>
          ))}
        </ul>

        <div className="flex w-[228px] shrink-0 flex-col gap-1.5">
          {job.districts.length > 1 ? (
            <label className="flex items-center gap-2 text-[11px] text-ink-3">
              <span className="shrink-0">District</span>
              <select
                aria-label={`District for ${job.name}`}
                className="h-[28px] min-w-0 flex-1 rounded-[5px] border border-line bg-inset px-2 text-[12px] text-ink"
                value={selectedDistrict ?? ""}
                onChange={(event) => onDistrict(event.target.value)}
              >
                {job.districts.map((district) => (
                  <option key={district.id} value={district.id}>
                    {district.name}
                  </option>
                ))}
              </select>
            </label>
          ) : (
            <div className="truncate text-[11px] text-ink-3" title={selectedName}>
              In {selectedName || "no district"}
            </div>
          )}
          <button
            type="button"
            className={job.available ? "btn btn-primary h-[34px] w-full text-[12.5px]" : "btn btn-secondary h-[34px] w-full text-[12.5px]"}
            disabled={!job.available || busy}
            title={job.available ? `Start ${job.name}` : (job.unavailableReason ?? "Locked")}
            onClick={onStart}
          >
            {busy ? (
              <>
                <RefreshCw size={14} className="animate-spin" aria-hidden />
                Running…
              </>
            ) : job.available ? (
              <>
                <Zap size={14} strokeWidth={2} aria-hidden />
                Start job
              </>
            ) : (
              "Locked"
            )}
          </button>
          {!job.available && job.unavailableReason ? (
            <p className="text-[10.5px] leading-[14px] text-crimson-text">{job.unavailableReason}</p>
          ) : (
            <p className="text-[10.5px] leading-[14px] text-ink-3">
              {job.cooldownDisplay} · resolves at once · {job.costDisplay ?? "No upfront cost"}
            </p>
          )}
        </div>
      </div>
    </section>
  );
}

/** Start a Job screen: real catalogue from the content pack, real outcomes. */
export function JobsPage() {
  const navigate = useNavigate();
  const [notice, setNotice] = useNotice();
  const [phase, setPhase] = useState<Phase>("loading");
  const [ready, setReady] = useState<ReadyState | null>(null);
  const [needsWorld, setNeedsWorld] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [outcome, setOutcome] = useState<JobOutcomeView | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [districtChoices, setDistrictChoices] = useState<Record<string, string>>({});

  useEffect(() => {
    let cancelled = false;
    fetchJobs()
      .then((screen) => {
        if (cancelled) {
          return;
        }
        if (screen.kind === "needsWorld") {
          setNeedsWorld(true);
          setPhase("ready");
          return;
        }
        setReady({ dashboard: screen.dashboard, load: screen.load, jobs: screen.jobs });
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

  const start = useCallback(
    (job: JobView) => {
      const districtId =
        districtChoices[job.defId] ?? job.districts.find((d) => d.selected)?.id ?? job.districts[0]?.id;
      setBusyId(job.defId);
      setActionError(null);
      startJob({ crimeId: job.defId, districtId: districtId ?? null })
        .then((run) => {
          setReady({ dashboard: run.dashboard, load: run.load, jobs: run.jobs });
          setOutcome(run.outcome);
        })
        .catch((cause: unknown) => {
          setActionError(cause instanceof Error ? cause.message : String(cause));
        })
        .finally(() => setBusyId(null));
    },
    [districtChoices],
  );

  if (needsWorld) {
    return <Navigate to="/" replace />;
  }

  if (phase === "loading") {
    return (
      <div className="flex h-full items-center justify-center bg-void" role="status" aria-live="polite">
        <div className="flex flex-col items-center gap-2.5">
          <RefreshCw size={22} className="animate-spin text-gold" aria-hidden />
          <span className="text-[13px] text-ink-2">Opening the job board…</span>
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
              <h1 className="text-[16px] font-bold text-ink">We could not open the job board</h1>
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

  const { dashboard, load, jobs } = ready;
  const { character, resources } = dashboard;

  return (
    <div className="flex h-full min-w-0 flex-col overflow-hidden bg-void">
      <DashboardTopNav view={dashboard} activeTab="crimes" onNotice={setNotice} />
      <ResourceStrip view={dashboard} onNotice={setNotice} />

      <div className="grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_292px] gap-[10px] overflow-hidden p-[10px] 2xl:grid-cols-[minmax(0,1fr)_320px]">
        <main className="flex min-h-0 min-w-0 flex-col gap-[10px] overflow-y-auto pr-0.5" aria-label="Start a Job">
          <section className="panel shrink-0 p-3.5" aria-label="Job board overview">
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div className="min-w-0">
                <h1 className="flex items-center gap-2 text-[20px] font-bold leading-[26px] text-gold-bright">
                  <Crosshair size={20} strokeWidth={2} className="text-crimson-bright" aria-hidden />
                  Start a Job
                </h1>
                <p className="mt-1 text-[12.5px] leading-[18px] text-ink-2">{jobs.summary}</p>
              </div>
              <div className="flex shrink-0 flex-wrap items-center gap-2">
                <span className="pill pill-neutral">{character.rankName} · Level {character.level}</span>
                <span className="pill pill-neutral">Day {dashboard.world.day.toLocaleString("en-US")}</span>
              </div>
            </div>
            <div className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-4">
              <StatTile label="Wallet" value={resources.cashDisplay} valueClass="text-cash" hint={`${resources.cashPerHourDisplay} from businesses`} />
              <StatTile
                label="Heat"
                value={`${jobs.heat} · Wanted ${jobs.wantedLevel}`}
                valueClass="text-police"
                hint="Heat lowers your success chance and fades each day"
              />
              <StatTile label="Open jobs" value={`${jobs.availableCount} open`} valueClass="text-cash" hint={`${jobs.lockedCount} locked by requirements`} />
              <StatTile
                label="Next tick"
                value={`in ${dashboard.world.nextTickSeconds}s`}
                valueClass={load.offlineCapped ? "text-gold" : "text-ink"}
                hint={load.catchUpLabel ?? "The world advances on the real clock"}
              />
            </div>
            {jobs.layLowNotice ? (
              <div className="mb-2 flex items-start gap-2 rounded-[5px] border border-gold-line bg-[rgba(210,165,72,0.09)] px-2.5 py-2 text-[11.5px] text-gold-bright" role="status">
                <CircleAlert size={14} strokeWidth={2} className="mt-0.5 shrink-0" aria-hidden />
                <span>{jobs.layLowNotice}</span>
              </div>
            ) : null}
            {jobs.jailNotice ? (
              <div
                className="mt-3 flex items-start gap-2 rounded-[5px] border border-[rgba(91,127,166,0.7)] bg-[rgba(91,127,166,0.14)] px-3 py-2 text-[12px] leading-[17px] text-ink"
                role="alert"
              >
                <ShieldAlert size={15} className="mt-0.5 shrink-0 text-police" aria-hidden />
                <span>{jobs.jailNotice}</span>
              </div>
            ) : null}
            {load.offlineCapped && load.catchUpLabel ? (
              <div
                className="mt-3 flex items-start gap-2 rounded-[5px] border border-gold-line bg-[rgba(210,165,72,0.10)] px-3 py-2 text-[12px] leading-[17px] text-gold-bright"
                role="status"
              >
                <Flame size={15} className="mt-0.5 shrink-0" aria-hidden />
                <span>{load.catchUpLabel}</span>
              </div>
            ) : null}
          </section>

          {outcome ? <OutcomePanel outcome={outcome} onDismiss={() => setOutcome(null)} /> : null}

          {actionError ? (
            <div
              className="flex items-start gap-2 rounded-[6px] border border-[rgba(224,36,58,0.6)] bg-[rgba(224,36,58,0.12)] px-3 py-2 text-[12px] leading-[17px] text-crimson-text"
              role="alert"
            >
              <CircleAlert size={15} className="mt-0.5 shrink-0" aria-hidden />
              <span>{actionError}</span>
            </div>
          ) : null}

          {jobs.jobs.map((job) => (
            <JobCard
              key={job.defId}
              job={job}
              busy={busyId === job.defId}
              districtChoice={districtChoices[job.defId]}
              onDistrict={(districtId) =>
                setDistrictChoices((current) => ({ ...current, [job.defId]: districtId }))
              }
              onStart={() => start(job)}
            />
          ))}
        </main>

        <aside className="flex min-h-0 flex-col gap-[8px] overflow-y-auto pr-0.5" aria-label="Job log and help">
          <section className="panel-gradient shrink-0 p-3" aria-label="Job log">
            <h2 className="mb-2 flex items-center gap-1.5 text-[15px] font-bold text-gold">
              <CircleDollarSign size={15} strokeWidth={2} aria-hidden />
              Job Log
            </h2>
            {jobs.recent.length === 0 ? (
              <p className="text-[12px] leading-[17px] text-ink-2">
                No jobs tried yet. Every attempt is recorded here with its real result.
              </p>
            ) : (
              <ul className="space-y-1.5">
                {jobs.recent.map((entry) => (
                  <li
                    key={entry.id}
                    className="flex items-center gap-2 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-1.5"
                  >
                    <span
                      className={`h-2 w-2 shrink-0 rounded-full ${
                        entry.success ? "bg-cash" : entry.arrested ? "bg-police" : "bg-crimson-bright"
                      }`}
                      aria-hidden
                    />
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-[12px] font-semibold text-ink" title={entry.title}>
                        {entry.title}
                      </div>
                      <div className="text-[10.5px] text-ink-3">
                        {entry.head} · {entry.timeLabel}
                      </div>
                    </div>
                    <span
                      className={`tabular shrink-0 text-[11.5px] font-semibold ${
                        entry.success ? "text-cash" : "text-ink-2"
                      }`}
                    >
                      {entry.cashDeltaDisplay}
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </section>

          <section className="panel-gradient shrink-0 p-3" aria-label="How jobs work">
            <h2 className="mb-1.5 text-[15px] font-bold text-gold">How Jobs Work</h2>
            <ul className="space-y-1.5 text-[11.5px] leading-[16px] text-ink-2">
              <li>
                <span className="font-semibold text-ink">Success chance</span> comes from the rules
                engine: base chance, your {character.rankName.toLowerCase()} attribute, difficulty and a
                heat penalty. It is clamped between 5% and 95%.
              </li>
              <li>
                <span className="font-semibold text-ink">Payout</span> is a range. On success the engine
                rolls one amount inside it and posts it to your wallet through the ledger.
              </li>
              <li>
                <span className="font-semibold text-ink">Failure</span> pays nothing, adds half the heat,
                and can end in arrest. A failed job halves its cooldown.
              </li>
              <li>
                <span className="font-semibold text-ink">Arrest</span> sends you to jail for one day plus
                your wanted level. You cannot start a job until the tick pipeline releases you.
              </li>
            </ul>
          </section>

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
