import {
  ArrowLeft,
  Banknote,
  CircleAlert,
  Clock,
  EyeOff,
  Gavel,
  RefreshCw,
  Scale,
  Shield,
  ShieldAlert,
  Siren,
  UserCheck,
  Users,
  X,
} from "lucide-react";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { Navigate, useNavigate } from "react-router-dom";

import {
  bribeOfficial,
  dashboard,
  hireLawyer,
  jailLawyer,
  layLow,
  orderCrew,
  payFixer,
  serveJailDay,
  type DashboardView,
  type DistrictHeatView,
  type InvestigationView,
  type PoliceActionResult,
  type PoliceRecordView,
} from "../../lib/ipc";
import { DashboardTopNav } from "./DashboardTopNav";
import { ResourceStrip } from "./ResourceStrip";
import { useNotice } from "./useNotice";

type Phase = "loading" | "ready" | "error";

type ActionKind =
  | "bribe"
  | "lay_low"
  | "lawyer"
  | "jail_lawyer"
  | "fixer"
  | "crew"
  | "serve";

type PendingAction = {
  kind: ActionKind;
  title: string;
  body: string;
  costLabel: string;
  confirmLabel: string;
  danger?: boolean;
  investigation?: InvestigationView;
};

function heatTone(level: string): string {
  switch (level) {
    case "crackdown":
      return "border-crimson-line bg-[rgba(178,34,52,0.18)] text-crimson-text";
    case "hot":
      return "border-crimson-line bg-[rgba(178,34,52,0.10)] text-crimson-text";
    case "watched":
      return "border-gold-line bg-[rgba(210,165,72,0.10)] text-gold";
    default:
      return "border-line bg-inset text-ink-2";
  }
}

function heatIcon(level: string): ReactNode {
  if (level === "crackdown") {
    return <Siren size={12} strokeWidth={2} aria-hidden />;
  }
  if (level === "hot") {
    return <ShieldAlert size={12} strokeWidth={2} aria-hidden />;
  }
  if (level === "watched") {
    return <Shield size={12} strokeWidth={2} aria-hidden />;
  }
  return <EyeOff size={12} strokeWidth={2} aria-hidden />;
}

function ConfirmDialog({
  action,
  busy,
  error,
  onCancel,
  onConfirm,
}: {
  action: PendingAction;
  busy: boolean;
  error: string | null;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-[rgba(0,0,0,0.72)] p-4"
      role="presentation"
      onClick={() => {
        if (!busy) {
          onCancel();
        }
      }}
    >
      <div
        className="panel-gold w-full max-w-[480px] p-4"
        role="dialog"
        aria-modal="true"
        aria-label={`Confirm ${action.title}`}
        onClick={(event) => event.stopPropagation()}
      >
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-start gap-2.5">
            <div className="flex h-[38px] w-[38px] shrink-0 items-center justify-center rounded-[5px] border border-crimson-line bg-[rgba(178,34,52,0.14)]">
              <ShieldAlert size={19} strokeWidth={1.75} className="text-crimson-bright" aria-hidden />
            </div>
            <div>
              <h2 className="text-[17px] font-bold leading-[22px] text-gold-bright">{action.title}</h2>
              <p className="mt-0.5 text-[11.5px] text-ink-3">Cost: {action.costLabel}</p>
            </div>
          </div>
          <button
            type="button"
            className="icon-btn h-7 w-7"
            aria-label="Close confirm dialog"
            disabled={busy}
            onClick={onCancel}
          >
            <X size={15} strokeWidth={2} aria-hidden />
          </button>
        </div>
        <p className="mt-3 text-[12px] leading-[18px] text-ink-2">{action.body}</p>
        {error ? (
          <div
            className="mt-2.5 flex items-start gap-2 rounded-[5px] border border-crimson-line bg-[rgba(178,34,52,0.12)] px-2.5 py-2 text-[11.5px] leading-[16px] text-crimson-text"
            role="alert"
          >
            <CircleAlert size={14} strokeWidth={2} className="mt-0.5 shrink-0" aria-hidden />
            <span>{error}</span>
          </div>
        ) : null}
        <div className="mt-3.5 flex justify-end gap-2">
          <button
            type="button"
            className="btn btn-secondary h-[34px] px-3.5 text-[12px]"
            disabled={busy}
            onClick={onCancel}
          >
            Cancel
          </button>
          <button
            type="button"
            className={`btn h-[34px] px-3.5 text-[12px] font-bold ${action.danger ? "btn-danger" : "btn-gold"}`}
            disabled={busy}
            onClick={onConfirm}
          >
            {busy ? "Working…" : action.confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}

function DistrictHeatRow({ district }: { district: DistrictHeatView }) {
  return (
    <li
      className="flex min-w-0 flex-col gap-1 rounded-[4px] border border-line-subtle bg-inset/60 px-2.5 py-2"
      aria-label={`District heat: ${district.districtName}`}
      title={`${district.districtName}: ${district.heatLabel}. ${district.nextAction} ${district.coolingLabel}.`}
    >
      <div className="flex items-center justify-between gap-2">
        <div className="min-w-0">
          <div className="truncate text-[12.5px] font-bold leading-[16px] text-ink">{district.districtName}</div>
          <div className="truncate text-[10.5px] leading-[14px] text-ink-3">
            {district.controlledByPlayer ? "Your crew" : district.holderName}
          </div>
        </div>
        <span
          className={`inline-flex shrink-0 items-center gap-1 rounded-[3px] border px-2 py-0.5 text-[11px] font-bold leading-[16px] ${heatTone(district.level)}`}
          title={district.heatLabel}
        >
          {heatIcon(district.level)}
          {district.heatLabel}
        </span>
      </div>
      {district.investigationStageLabel ? (
        <div className="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[10.5px] leading-[14px] text-crimson-text">
          <span className="font-semibold">Investigation: {district.investigationStageLabel}</span>
          <span>{district.investigationCountdownLabel}</span>
        </div>
      ) : district.heat >= 150 ? (
        <div className="truncate text-[10.5px] leading-[14px] text-ink-3" title={district.nextAction}>
          {district.nextAction}
        </div>
      ) : null}
    </li>
  );
}

function InvestigationCard({
  investigation,
  onAction,
}: {
  investigation: InvestigationView;
  onAction: (action: PendingAction) => void;
}) {
  return (
    <li
      className="rounded-[5px] border border-crimson-line bg-[linear-gradient(160deg,rgba(178,34,52,0.16)_0%,rgba(15,15,18,0.94)_55%,rgba(8,8,10,0.98)_100%)] p-3"
      aria-label={`Investigation: ${investigation.districtName}`}
    >
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="min-w-0">
          <h3 className="truncate text-[14px] font-bold leading-[19px] text-ink">{investigation.districtName}</h3>
          <p className="mt-0.5 text-[11px] leading-[15px] text-ink-3">
            {investigation.districtId} · opened {investigation.startedTimeLabel} · {investigation.heatLabel}
          </p>
        </div>
        <span className="pill pill-crimson shrink-0">{investigation.stageLabel}</span>
      </div>

      <ol className="mt-2.5 flex items-center gap-1.5" aria-label="Investigation stages">
        {investigation.stages.map((stage, index) => {
          const done = index < investigation.stageIndex;
          const current = index === investigation.stageIndex;
          return (
            <li key={stage} className="flex min-w-0 flex-1 items-center gap-1.5">
              <span
                className={`flex h-[22px] min-w-0 flex-1 items-center justify-center truncate rounded-[3px] border px-1.5 text-[10px] font-semibold leading-none ${
                  current
                    ? "border-crimson-bright bg-[rgba(178,34,52,0.24)] text-ink"
                    : done
                      ? "border-gold-line bg-[rgba(210,165,72,0.10)] text-gold"
                      : "border-line-subtle bg-inset text-ink-3"
                }`}
              >
                {index + 1}. {stage}
              </span>
            </li>
          );
        })}
        <li className="flex h-[22px] shrink-0 items-center rounded-[3px] border border-line bg-inset px-1.5 text-[10px] font-semibold leading-none text-ink-3">
          Raid
        </li>
      </ol>

      <div className="mt-2.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11.5px]">
        <span className="inline-flex items-center gap-1.5 font-bold text-gold">
          <Clock size={13} strokeWidth={2} aria-hidden />
          {investigation.countdownLabel} left
        </span>
        <span className="text-ink-3">Stage ends {investigation.stageEndsDayLabel}</span>
        <span className="text-ink-3">
          Wanted level {investigation.wantedLevel}
        </span>
      </div>
      <p className="mt-2 text-[11.5px] leading-[16px] text-ink-2">{investigation.story}</p>

      <div className="mt-2.5 rounded-[4px] border border-line-subtle bg-inset/70 px-2.5 py-2">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="min-w-0">
            <div className="text-[11.5px] font-bold leading-[15px] text-ink">
              {investigation.officialTitle} {investigation.officialName}
            </div>
            <div className="mt-0.5 text-[10.5px] leading-[14px] text-ink-3">
              Bribe price scales with heat, rank and notoriety; closes the case and cuts heat 250.
            </div>
          </div>
          <span className="pill pill-gold shrink-0">{investigation.bribeCostDisplay}</span>
        </div>
        {investigation.bribeBlockReason ? (
          <p className="mt-1.5 text-[10.5px] leading-[14px] text-crimson-text">{investigation.bribeBlockReason}</p>
        ) : null}
        <div className="mt-2 flex flex-wrap items-center gap-2">
          <button
            type="button"
            className="btn btn-gold h-[30px] px-3 text-[11.5px] font-bold"
            disabled={!investigation.canBribe}
            title={investigation.bribeBlockReason ?? "Bribe this official now."}
            onClick={() =>
              onAction({
                kind: "bribe",
                title: `Bribe ${investigation.officialTitle} ${investigation.officialName}?`,
                body: `Pay ${investigation.bribeCostDisplay} from your wallet. The investigation in ${investigation.districtName} closes and district heat drops by 250. Bribes have a 5-day cooldown.`,
                costLabel: investigation.bribeCostDisplay,
                confirmLabel: `Bribe · ${investigation.bribeCostDisplay}`,
                danger: true,
                investigation,
              })
            }
          >
            Bribe official · {investigation.bribeCostDisplay}
          </button>
          <span className="text-[10.5px] text-ink-3">{investigation.nextAction}</span>
        </div>
      </div>
    </li>
  );
}

function PoliceLogRow({ record }: { record: PoliceRecordView }) {
  const tone =
    record.kind === "raid" || record.outcome === "player_arrested"
      ? "border-crimson-line bg-[rgba(178,34,52,0.10)]"
      : record.kind === "bribe" || record.kind === "lawyer" || record.kind === "fixer"
        ? "border-gold-line bg-[rgba(210,165,72,0.07)]"
        : "border-line-subtle bg-inset/60";
  return (
    <li className={`rounded-[4px] border px-2.5 py-2 ${tone}`} aria-label={`Police record: ${record.title}`}>
      <div className="flex flex-wrap items-center justify-between gap-x-2 gap-y-0.5">
        <div className="flex min-w-0 items-center gap-1.5">
          <span className="pill pill-neutral shrink-0">{record.kindLabel}</span>
          <span className="truncate text-[12px] font-bold text-ink">{record.title}</span>
        </div>
        <span className="shrink-0 text-[10px] text-ink-3">
          {record.dayLabel} · {record.timeLabel}
        </span>
      </div>
      <p className="mt-1 text-[11px] leading-[15px] text-ink-2">{record.message}</p>
      <div className="mt-1 flex flex-wrap items-center gap-x-2 text-[10px] text-ink-3">
        <span>{record.districtName}</span>
        {record.costCents > 0 || record.costDisplay !== "No cash cost" ? (
          <>
            <span aria-hidden>·</span>
            <span className="font-semibold text-gold">{record.costDisplay}</span>
          </>
        ) : null}
        <span aria-hidden>·</span>
        <span>{record.outcomeLabel}</span>
      </div>
    </li>
  );
}

/** Police screen: heat by district, live investigations, wanted level and the next action. */
export function PolicePage() {
  const navigate = useNavigate();
  const [notice, setNotice] = useNotice();
  const [phase, setPhase] = useState<Phase>("loading");
  const [view, setView] = useState<DashboardView | null>(null);
  const [needsWorld, setNeedsWorld] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [pending, setPending] = useState<PendingAction | null>(null);
  const [busy, setBusy] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      const state = await dashboard();
      if (cancelled) {
        return;
      }
      if (state.kind !== "ready") {
        setNeedsWorld(true);
        setPhase("ready");
        return;
      }
      setView(state.dashboard);
      setError(null);
      setNeedsWorld(false);
      setPhase("ready");
    })().catch((cause: unknown) => {
      if (!cancelled) {
        setError(cause instanceof Error ? cause.message : String(cause));
        setPhase("error");
      }
    });
    return () => {
      cancelled = true;
    };
  }, [attempt]);

  const retry = useCallback(() => {
    setView(null);
    setError(null);
    setNeedsWorld(false);
    setPhase("loading");
    setAttempt((count) => count + 1);
  }, []);

  const runAction = useCallback(
    async (action: PendingAction): Promise<PoliceActionResult> => {
      switch (action.kind) {
        case "bribe":
          return bribeOfficial({ districtId: action.investigation?.districtId ?? "" });
        case "lay_low":
          return layLow({});
        case "lawyer":
          return hireLawyer({});
        case "jail_lawyer":
          return jailLawyer({});
        case "fixer":
          return payFixer({});
        case "crew":
          return orderCrew({});
        default:
          return serveJailDay({});
      }
    },
    [],
  );

  const confirm = useCallback(async () => {
    if (!pending) {
      return;
    }
    setBusy(true);
    setActionError(null);
    try {
      const result = await runAction(pending);
      setView(result.dashboard);
      setPending(null);
      setNotice(result.notice.message);
    } catch (cause: unknown) {
      setActionError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(false);
    }
  }, [pending, runAction, setNotice]);

  const closeDialog = useCallback(() => {
    if (!busy) {
      setPending(null);
      setActionError(null);
    }
  }, [busy]);

  if (needsWorld) {
    return <Navigate to="/" replace />;
  }

  if (phase === "loading") {
    return (
      <div className="flex min-h-screen items-center justify-center bg-void text-[13px] text-ink-2">
        <RefreshCw size={16} className="mr-2 animate-spin" aria-hidden />
        Reading police files…
      </div>
    );
  }

  if (phase === "error" || !view) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-void p-6">
        <div className="panel max-w-[460px] p-4" role="alert">
          <h1 className="text-[16px] font-bold text-gold-bright">The police files did not load</h1>
          <p className="mt-1.5 text-[12px] leading-[18px] text-ink-2">{error ?? "Unknown error."}</p>
          <button type="button" className="btn btn-gold mt-3 h-[32px] px-3 text-[12px] font-bold" onClick={retry}>
            Try again
          </button>
        </div>
      </div>
    );
  }

  const police = view.police;
  const anyInvestigation = police.investigations.length > 0;

  return (
    <div className="flex h-full min-h-0 flex-col overflow-hidden bg-void text-ink">
      <DashboardTopNav view={view} activeTab="police" onNotice={setNotice} />
      <ResourceStrip view={view} onNotice={setNotice} />
      <main className="mx-auto flex min-h-0 w-full max-w-[1440px] flex-1 flex-col gap-2.5 overflow-y-auto px-3 py-3 2xl:max-w-[1560px] 2xl:px-4">
        <header className="flex shrink-0 flex-wrap items-center justify-between gap-2">
          <div className="flex min-w-0 items-center gap-2.5">
            <button type="button" className="icon-btn h-8 w-8" aria-label="Back to Empire" onClick={() => navigate("/")}>
              <ArrowLeft size={16} strokeWidth={1.9} aria-hidden />
            </button>
            <div className="min-w-0">
              <h1 className="flex items-center gap-2 text-[20px] font-bold leading-[26px] text-gold-bright">
                <ShieldAlert size={20} strokeWidth={1.9} className="text-crimson-bright" aria-hidden />
                Police
              </h1>
              <p className="truncate text-[11px] leading-[15px] text-ink-3">
                What the police will do to you and what you can do now.
              </p>
            </div>
          </div>
          <button type="button" className="btn btn-secondary h-[30px] px-2.5 text-[11.5px]" onClick={retry}>
            <RefreshCw size={13} strokeWidth={2} aria-hidden />
            Refresh
          </button>
        </header>

        {notice ? (
          <div
            role="status"
            className="shrink-0 rounded-[4px] border border-gold-line bg-[rgba(210,165,72,0.09)] px-3 py-2 text-[11.5px] leading-[16px] text-gold-bright"
          >
            {notice}
          </div>
        ) : null}

        <section aria-label="Police standing" className="grid shrink-0 grid-cols-2 gap-1.5 sm:grid-cols-3 xl:grid-cols-5">
          <div className="min-w-0 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2">
            <div className="label-caps truncate text-[9.5px] text-ink-3">Wanted level</div>
            <div className={`tabular mt-0.5 truncate text-[14px] font-bold leading-[18px] ${police.wantedLevel > 0 ? "text-crimson-text" : "text-ink"}`}>
              {police.wantedLabel}
            </div>
            <div className="truncate text-[10px] text-ink-3">Character heat {police.heat}</div>
          </div>
          <div className="min-w-0 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2">
            <div className="label-caps truncate text-[9.5px] text-ink-3">Notoriety</div>
            <div className="tabular mt-0.5 truncate text-[14px] font-bold leading-[18px] text-gold">
              {police.notoriety} · {police.notorietyLabel}
            </div>
            <div className="truncate text-[10px] text-ink-3">Opens tier 3 crimes; raises prices</div>
          </div>
          <div className="min-w-0 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2">
            <div className="label-caps truncate text-[9.5px] text-ink-3">Criminal rank</div>
            <div className="truncate text-[14px] font-bold leading-[18px] text-ink">{police.rankName}</div>
            <div className="truncate text-[10px] text-ink-3">Rank index {police.rankIndex}</div>
          </div>
          <div className="min-w-0 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2">
            <div className="label-caps truncate text-[9.5px] text-ink-3">Live investigations</div>
            <div className={`tabular mt-0.5 truncate text-[14px] font-bold leading-[18px] ${anyInvestigation ? "text-crimson-text" : "text-ink"}`}>
              {police.investigations.length}
            </div>
            <div className="truncate text-[10px] text-ink-3">
              {police.investigations[0]?.countdownLabel ?? "No active countdown"}
            </div>
          </div>
          <div className="min-w-0 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2">
            <div className="label-caps truncate text-[9.5px] text-ink-3">Lay low / lawyer</div>
            <div className="mt-0.5 truncate text-[13px] font-bold leading-[18px] text-ink">
              {police.layLowActive ? `Lay low ${police.layLowDaysLeft}d` : "Not laying low"}
              {" · "}
              {police.lawyerActive ? `Lawyer ${police.lawyerDaysLeft}d` : "No lawyer"}
            </div>
            <div className="truncate text-[10px] text-ink-3">
              {police.jailed && police.releaseDayLabel ? `Release ${police.releaseDayLabel}` : "Keep cover ready"}
            </div>
          </div>
        </section>

        <section
          className={`shrink-0 rounded-[5px] border px-3 py-2.5 ${
            police.jailed || anyInvestigation
              ? "border-crimson-line bg-[rgba(178,34,52,0.10)]"
              : "border-gold-line bg-[rgba(210,165,72,0.07)]"
          }`}
          aria-label="Next action"
        >
          <div className="label-caps text-[9.5px] text-ink-3">Next action</div>
          <p className="mt-0.5 text-[12.5px] font-semibold leading-[18px] text-ink">{police.nextAction}</p>
        </section>

        <div className="grid min-h-0 shrink-0 grid-cols-1 gap-2.5 xl:grid-cols-[minmax(0,1.35fr)_minmax(0,1fr)]">
          <div className="flex min-w-0 flex-col gap-2.5">
            <section className="panel p-3" aria-label="Live investigations">
              <div className="flex items-center justify-between gap-2">
                <h2 className="flex items-center gap-1.5 text-[14px] font-bold text-gold-bright">
                  <ShieldAlert size={15} strokeWidth={1.8} aria-hidden />
                  Live investigations
                </h2>
                <span className="text-[10.5px] text-ink-3">
                  Patrols → Warrants → Raid Squad → Raid
                </span>
              </div>
              {anyInvestigation ? (
                <ol className="mt-2 space-y-2">
                  {police.investigations.map((investigation) => (
                    <InvestigationCard key={investigation.id} investigation={investigation} onAction={setPending} />
                  ))}
                </ol>
              ) : (
                <p className="mt-2 rounded-[4px] border border-line-subtle bg-inset/60 px-2.5 py-2 text-[11.5px] leading-[16px] text-ink-2">
                  No open case. A district investigation opens when district heat reaches 300 (Hot). Above 600 it is a
                  Crackdown.
                </p>
              )}
            </section>

            <section className="panel p-3" aria-label="District heat">
              <div className="flex items-center justify-between gap-2">
                <h2 className="flex items-center gap-1.5 text-[14px] font-bold text-gold-bright">
                  <Shield size={15} strokeWidth={1.8} aria-hidden />
                  District heat
                </h2>
                <span className="text-[10.5px] text-ink-3">Quiet · Watched · Hot · Crackdown</span>
              </div>
              <ul className="mt-2 grid gap-1.5" style={{ gridTemplateColumns: "repeat(auto-fit, minmax(min(100%, 250px), 1fr))" }}>
                {police.districts.map((district) => (
                  <DistrictHeatRow key={district.districtId} district={district} />
                ))}
              </ul>
            </section>
          </div>

          <div className="flex min-w-0 flex-col gap-2.5">
            {police.jailed ? (
              <section
                className="panel border-crimson-line p-3"
                aria-label="Jail"
              >
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <h2 className="flex items-center gap-1.5 text-[14px] font-bold text-crimson-text">
                      <Gavel size={15} strokeWidth={1.8} aria-hidden />
                      In jail
                    </h2>
                    <p className="mt-0.5 text-[11.5px] leading-[16px] text-ink-2">
                      Release {police.releaseDayLabel ?? "soon"}
                      {police.jailRemainingDisplay ? ` · ${police.jailRemainingDisplay} left` : ""}. No crimes or attacks.
                    </p>
                  </div>
                  <span className="pill pill-crimson shrink-0">{police.jailRemainingDays}d left</span>
                </div>
                <div className="mt-2 rounded-[4px] border border-line-subtle bg-inset/70 px-2.5 py-2">
                  <div className="text-[11.5px] font-bold text-ink">Jail actions</div>
                  <div className="mt-0.5 text-[10.5px] leading-[14px] text-ink-3">
                    {police.crewIncomeShareLabel}
                  </div>
                  <div className="mt-2 grid grid-cols-1 gap-1.5 sm:grid-cols-2 xl:grid-cols-3">
                    <button
                      type="button"
                      className="btn btn-gold h-[30px] justify-start px-2.5 text-[11px] font-bold"
                      disabled={!police.canJailLawyer}
                      title={police.jailLawyerBlockReason ?? "Work the case down one day."}
                      onClick={() =>
                        setPending({
                          kind: "jail_lawyer",
                          title: "Hire a lawyer to work the case down?",
                          body: `Pay ${police.jailLawyerCostDisplay}. The lawyer cuts one day from your sentence; the last day releases you now. 1-day cooldown.`,
                          costLabel: police.jailLawyerCostDisplay,
                          confirmLabel: `Work case · ${police.jailLawyerCostDisplay}`,
                        })
                      }
                    >
                      <Scale size={13} strokeWidth={2} aria-hidden />
                      Lawyer · {police.jailLawyerCostDisplay}
                    </button>
                    <button
                      type="button"
                      className="btn btn-gold h-[30px] justify-start px-2.5 text-[11px] font-bold"
                      disabled={!police.canPayFixer}
                      title={police.fixerBlockReason ?? "Pay a fixer for early release."}
                      onClick={() =>
                        setPending({
                          kind: "fixer",
                          title: "Pay a fixer for early release?",
                          body: `Pay ${police.fixerCostDisplay}. You walk out now instead of ${police.releaseDayLabel ?? "your release day"}. 3-day cooldown after use.`,
                          costLabel: police.fixerCostDisplay,
                          confirmLabel: `Pay fixer · ${police.fixerCostDisplay}`,
                          danger: true,
                        })
                      }
                    >
                      <UserCheck size={13} strokeWidth={2} aria-hidden />
                      Fixer · {police.fixerCostDisplay}
                    </button>
                    <button
                      type="button"
                      className="btn btn-secondary h-[30px] justify-start px-2.5 text-[11px]"
                      disabled={!police.canOrderCrew}
                      title={police.orderCrewBlockReason ?? "Order the crew to keep businesses running at half income."}
                      onClick={() =>
                        setPending({
                          kind: "crew",
                          title: "Order the crew to run your businesses?",
                          body: `Pay ${police.orderCrewCostDisplay}. Your businesses keep posting 50% income while you are jailed, until release.`,
                          costLabel: police.orderCrewCostDisplay,
                          confirmLabel: `Order crew · ${police.orderCrewCostDisplay}`,
                        })
                      }
                    >
                      <Users size={13} strokeWidth={2} aria-hidden />
                      Order crew · {police.orderCrewCostDisplay}
                    </button>
                    <button
                      type="button"
                      className="btn btn-secondary h-[30px] justify-start px-2.5 text-[11px]"
                      disabled={!police.canServeTime}
                      title={police.serveTimeBlockReason ?? "Serve one full day in jail."}
                      onClick={() =>
                        setPending({
                          kind: "serve",
                          title: "Serve one day in jail?",
                          body: "Time moves forward one full day. Daily income, crew wages and any police or rival action for that day run as usual.",
                          costLabel: "One day of time",
                          confirmLabel: "Serve one day",
                        })
                      }
                    >
                      <Clock size={13} strokeWidth={2} aria-hidden />
                      {police.serveTimeLabel}
                    </button>
                  </div>
                  {!police.canJailLawyer && police.jailLawyerBlockReason ? (
                    <p className="mt-1.5 text-[10.5px] leading-[14px] text-crimson-text">{police.jailLawyerBlockReason}</p>
                  ) : null}
                  {!police.canPayFixer && police.fixerBlockReason && police.fixerBlockReason !== "You are not in jail." ? (
                    <p className="mt-1 text-[10.5px] leading-[14px] text-crimson-text">{police.fixerBlockReason}</p>
                  ) : null}
                  {!police.canOrderCrew && police.orderCrewBlockReason && police.orderCrewBlockReason !== "You are not in jail." ? (
                    <p className="mt-1 text-[10.5px] leading-[14px] text-crimson-text">{police.orderCrewBlockReason}</p>
                  ) : null}
                </div>
              </section>
            ) : null}

            <section className="panel p-3" aria-label="Legal and cover">
              <h2 className="flex items-center gap-1.5 text-[14px] font-bold text-gold-bright">
                <Scale size={15} strokeWidth={1.8} aria-hidden />
                Legal &amp; cover
              </h2>
              <div className="mt-2 grid grid-cols-1 gap-2">
                <div className="rounded-[4px] border border-line-subtle bg-inset/60 px-2.5 py-2">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="min-w-0">
                      <div className="text-[12px] font-bold leading-[16px] text-ink">Lay low</div>
                      <div className="mt-0.5 text-[10.5px] leading-[14px] text-ink-3">
                        {police.layLowActive
                          ? `Active until ${police.layLowUntilLabel ?? "soon"} (${police.layLowDaysLeft}d left).`
                          : `Blocks crimes and attacks; pauses investigations. Cooldown ${police.layLowCooldownDaysLeft}d.`}
                      </div>
                    </div>
                    <span className="pill pill-neutral shrink-0">{police.layLowDays}d</span>
                  </div>
                  <p className="mt-1 text-[10.5px] leading-[14px] text-ink-3">{police.layLowCostLabel}</p>
                  {police.layLowBlockReason ? (
                    <p className="mt-1 text-[10.5px] leading-[14px] text-crimson-text">{police.layLowBlockReason}</p>
                  ) : null}
                  <button
                    type="button"
                    className="btn btn-gold mt-2 h-[30px] px-3 text-[11.5px] font-bold"
                    disabled={!police.canLayLow}
                    title={police.layLowBlockReason ?? "Lay low for 3 days."}
                    onClick={() =>
                      setPending({
                        kind: "lay_low",
                        title: "Lay low for 3 days?",
                        body: "Crimes, war declarations and attacks are blocked. District heat drops by 200 now and cools 150 extra per day. Active investigation countdowns pause for 3 days. 5-day cooldown after use.",
                        costLabel: "3 days of lost action",
                        confirmLabel: "Lay low for 3 days",
                      })
                    }
                  >
                    <EyeOff size={13} strokeWidth={2} aria-hidden />
                    Lay low for {police.layLowDays} days
                  </button>
                </div>

                <div className="rounded-[4px] border border-line-subtle bg-inset/60 px-2.5 py-2">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="min-w-0">
                      <div className="text-[12px] font-bold leading-[16px] text-ink">Lawyer retainer</div>
                      <div className="mt-0.5 text-[10.5px] leading-[14px] text-ink-3">
                        {police.lawyerActive
                          ? `Active until ${police.lawyerUntilLabel ?? "soon"} (${police.lawyerDaysLeft}d left).`
                          : police.lawyerEffectLabel}
                      </div>
                    </div>
                    <span className="pill pill-gold shrink-0">{police.lawyerCostDisplay}</span>
                  </div>
                  {police.hireLawyerBlockReason ? (
                    <p className="mt-1 text-[10.5px] leading-[14px] text-crimson-text">{police.hireLawyerBlockReason}</p>
                  ) : null}
                  <button
                    type="button"
                    className="btn btn-gold mt-2 h-[30px] px-3 text-[11.5px] font-bold"
                    disabled={!police.canHireLawyer}
                    title={police.hireLawyerBlockReason ?? "Retain a lawyer up front."}
                    onClick={() =>
                      setPending({
                        kind: "lawyer",
                        title: "Retain a lawyer up front?",
                        body: `Pay ${police.lawyerCostDisplay}. For 5 days the next charge is softened: half the jail days and half the cash seized. 5-day cooldown after use.`,
                        costLabel: police.lawyerCostDisplay,
                        confirmLabel: `Retain · ${police.lawyerCostDisplay}`,
                      })
                    }
                  >
                    <Scale size={13} strokeWidth={2} aria-hidden />
                    Retain lawyer · {police.lawyerCostDisplay}
                  </button>
                </div>
              </div>
            </section>

            <section className="panel p-3" aria-label="Police log">
              <div className="flex items-center justify-between gap-2">
                <h2 className="flex items-center gap-1.5 text-[14px] font-bold text-gold-bright">
                  <Banknote size={15} strokeWidth={1.8} aria-hidden />
                  Police log
                </h2>
                <span className="text-[10.5px] text-ink-3">Newest first · {police.log.length} records</span>
              </div>
              {police.log.length > 0 ? (
                <ol className="mt-2 max-h-[260px] space-y-1.5 overflow-y-auto pr-1">
                  {police.log.map((record, index) => (
                    <PoliceLogRow key={`${record.atTick}-${record.kind}-${index}`} record={record} />
                  ))}
                </ol>
              ) : (
                <p className="mt-2 rounded-[4px] border border-line-subtle bg-inset/60 px-2.5 py-2 text-[11.5px] leading-[16px] text-ink-2">
                  No police records yet. Crimes raise district heat; heat brings investigations; ignored
                  investigations bring raids.
                </p>
              )}
            </section>
          </div>
        </div>
      </main>

      {pending ? (
        <ConfirmDialog
          action={pending}
          busy={busy}
          error={actionError}
          onCancel={closeDialog}
          onConfirm={confirm}
        />
      ) : null}
    </div>
  );
}
