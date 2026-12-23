import { CircleAlert, Coins, Handshake, RefreshCw, Shield, Swords, X } from "lucide-react";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { Navigate, useNavigate } from "react-router-dom";

import {
  dashboard,
  declareWar,
  demandTribute,
  offerTruce,
  pressRival,
  type DashboardState,
  type DashboardView,
  type RivalView,
  type WarRecordView,
} from "../../lib/ipc";
import { DashboardTopNav } from "./DashboardTopNav";
import { ResourceStrip } from "./ResourceStrip";
import { RivalCrest, RivalsPanel } from "./RivalsPanel";
import { useNotice } from "./useNotice";

type Phase = "loading" | "ready" | "error";
type WarActionKind = "declare" | "truce" | "tribute";
type WarAction = { kind: WarActionKind; rival: RivalView };

function PressRivalDialog({
  rival,
  busy,
  error,
  onCancel,
  onConfirm,
}: {
  rival: RivalView;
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
        aria-label="Confirm pressing a rival"
        onClick={(event) => event.stopPropagation()}
      >
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-start gap-2.5">
            <div className="flex h-[38px] w-[38px] shrink-0 items-center justify-center rounded-[5px] border border-crimson-line bg-[rgba(178,34,52,0.14)]">
              <Swords size={19} strokeWidth={1.75} className="text-crimson-bright" aria-hidden />
            </div>
            <div>
              <h2 className="text-[17px] font-bold leading-[22px] text-gold-bright">Press {rival.name}?</h2>
              <p className="mt-0.5 flex items-center gap-1.5 text-[11.5px] text-ink-3">
                <RivalCrest color={rival.crestColor} size={12} />
                {rival.temperamentLabel} · prefers {rival.preferredDistrictTypeLabel}
              </p>
            </div>
          </div>
          <button
            type="button"
            className="icon-btn h-7 w-7"
            aria-label="Close press dialog"
            disabled={busy}
            onClick={onCancel}
          >
            <X size={15} strokeWidth={2} aria-hidden />
          </button>
        </div>

        <div className="mt-3 rounded-[5px] border border-crimson-line bg-[rgba(178,34,52,0.10)] px-3 py-2.5">
          <div className="label-caps text-[9.5px] text-crimson-text">The risk in plain words</div>
          <ul className="mt-1 space-y-1 text-[11.5px] leading-[16px] text-ink-2">
            <li>· For 3 days {rival.name} is hostile and claims a district every day if it can afford one.</li>
            <li>· While pressed, it targets your districts first.</li>
            <li>· While hostile it may raid one of your districts each day. At most one raid runs per day across all rivals.</li>
            <li>· It still can never take your last district.</li>
            <li>· Pressing costs no cash and takes no district by itself.</li>
          </ul>
        </div>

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
            className="btn btn-gold h-[34px] px-3.5 text-[12px] font-bold"
            disabled={busy}
            onClick={onConfirm}
          >
            {busy ? "Pressing…" : `Press ${rival.name}`}
          </button>
        </div>
      </div>
    </div>
  );
}

function WarConfirmDialog({
  action,
  busy,
  error,
  onCancel,
  onConfirm,
}: {
  action: WarAction;
  busy: boolean;
  error: string | null;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  const { rival, kind } = action;
  const ariaLabel =
    kind === "declare" ? "Confirm declaring war" : kind === "truce" ? "Confirm truce offer" : "Confirm tribute demand";
  const heading =
    kind === "declare"
      ? `Declare war on ${rival.name}?`
      : kind === "truce"
        ? `Offer a truce to ${rival.name}?`
        : `Demand tribute from ${rival.name}?`;
  const confirmLabel =
    kind === "declare"
      ? `Declare war · ${rival.declareWarCostDisplay}`
      : kind === "truce"
        ? `Offer truce · ${rival.truceGiftDisplay}`
        : `Demand ${rival.tributeAmountDisplay}`;
  const busyLabel = kind === "declare" ? "Declaring war…" : kind === "truce" ? "Offering truce…" : "Demanding…";
  const icon =
    kind === "declare" ? (
      <Swords size={19} strokeWidth={1.75} className="text-crimson-bright" aria-hidden />
    ) : kind === "truce" ? (
      <Handshake size={19} strokeWidth={1.75} className="text-gold" aria-hidden />
    ) : (
      <Coins size={19} strokeWidth={1.75} className="text-gold" aria-hidden />
    );
  let body: ReactNode;
  if (kind === "declare") {
    body = (
      <>
        <div className="label-caps text-[9.5px] text-crimson-text">Cost and consequence</div>
        <ul className="mt-1 space-y-1 text-[11.5px] leading-[16px] text-ink-2">
          <li>· Pay {rival.declareWarCostDisplay} from your wallet through the ledger.</li>
          <li>· {rival.name} becomes hostile and may counter-raid one of your districts each day.</li>
          <li>· Attacks on this rival's districts unlock from District detail for $2,500.00 each.</li>
          <li>· One player attack is allowed per day, and no rival can take your last district.</li>
        </ul>
      </>
    );
  } else if (kind === "truce") {
    body = (
      <>
        <div className="label-caps text-[9.5px] text-gold">Gift and terms</div>
        <ul className="mt-1 space-y-1 text-[11.5px] leading-[16px] text-ink-2">
          <li>· Offer a gift of {rival.truceGiftDisplay}. It is paid only if {rival.name} accepts.</li>
          <li>· Acceptance uses temperament, relative strength and the rival's cash pool.</li>
          <li>· If accepted, raids and attacks stop for {rival.truceDays} days and the war stays declared.</li>
          <li>· The offer has a 10-day cooldown whether it is accepted or refused.</li>
        </ul>
      </>
    );
  } else {
    body = (
      <>
        <div className="label-caps text-[9.5px] text-gold">Demand and terms</div>
        <ul className="mt-1 space-y-1 text-[11.5px] leading-[16px] text-ink-2">
          <li>· Demand {rival.tributeAmountDisplay} from {rival.name}'s cash pool.</li>
          <li>· A rival that cannot pay always refuses; a weaker rival is more likely to pay.</li>
          <li>· Acceptance uses cash, temperament and relative strength. Refusal moves no cash.</li>
          <li>· The demand has a 7-day cooldown.</li>
        </ul>
      </>
    );
  }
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
        aria-label={ariaLabel}
        onClick={(event) => event.stopPropagation()}
      >
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-start gap-2.5">
            <div className="flex h-[38px] w-[38px] shrink-0 items-center justify-center rounded-[5px] border border-gold-line bg-[rgba(210,165,72,0.10)]">
              {icon}
            </div>
            <div>
              <h2 className="text-[17px] font-bold leading-[22px] text-gold-bright">{heading}</h2>
              <p className="mt-0.5 flex items-center gap-1.5 text-[11.5px] text-ink-3">
                <RivalCrest color={rival.crestColor} size={12} />
                {rival.temperamentLabel} · {rival.warStateLabel} · cash {rival.treasuryDisplay}
              </p>
            </div>
          </div>
          <button
            type="button"
            className="icon-btn h-7 w-7"
            aria-label="Close war dialog"
            disabled={busy}
            onClick={onCancel}
          >
            <X size={15} strokeWidth={2} aria-hidden />
          </button>
        </div>
        <div className="mt-3 rounded-[5px] border border-line-subtle bg-inset/70 px-3 py-2.5">{body}</div>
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
            className="btn btn-gold h-[34px] px-3.5 text-[12px] font-bold"
            disabled={busy}
            onClick={onConfirm}
          >
            {busy ? busyLabel : confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}

function WarResultDialog({
  result,
  onClose,
}: {
  result: { title: string; message: string };
  onClose: () => void;
}) {
  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-[rgba(0,0,0,0.72)] p-4"
      role="presentation"
      onClick={onClose}
    >
      <div
        className="panel-gold w-full max-w-[520px] p-4"
        role="dialog"
        aria-modal="true"
        aria-label="War result"
        onClick={(event) => event.stopPropagation()}
      >
        <div className="flex items-start justify-between gap-3">
          <h2 className="text-[17px] font-bold leading-[22px] text-gold-bright">{result.title}</h2>
          <button type="button" className="icon-btn h-7 w-7" aria-label="Close war result" onClick={onClose}>
            <X size={15} strokeWidth={2} aria-hidden />
          </button>
        </div>
        <p className="mt-2 text-[12px] leading-[18px] text-ink-2">{result.message}</p>
        <div className="mt-3.5 flex justify-end">
          <button type="button" className="btn btn-gold h-[34px] px-3.5 text-[12px] font-bold" onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    </div>
  );
}

function WarRecordRow({ record }: { record: WarRecordView }) {
  const playerAttacker = record.attacker === "player";
  const lost = record.outcome === "lost" || record.outcome === "repelled";
  return (
    <li
      className="rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2"
      aria-label={`War record: ${record.rivalName} ${record.kindLabel}`}
    >
      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-1.5">
            <span className={`pill shrink-0 ${playerAttacker ? "pill-gold" : "pill-crimson"}`}>
              {record.attackerLabel}
            </span>
            <span className="truncate text-[11.5px] font-semibold text-ink">
              {record.kindLabel}
              {record.districtName ? ` · ${record.districtName}` : ""}
            </span>
          </div>
          <div className="mt-0.5 text-[10px] text-ink-3">
            {record.rivalName} · {record.timeLabel}
            {record.attackScore > 0 || record.defenseScore > 0
              ? ` · Attack ${record.attackScore} vs Defence ${record.defenseScore}`
              : ""}
          </div>
        </div>
        <div className="flex shrink-0 flex-col items-end gap-0.5">
          <span className={`pill shrink-0 ${lost ? "pill-crimson" : "pill-neutral"}`}>{record.outcomeLabel}</span>
          <span className="text-[10px] text-ink-3">{record.costDisplay}</span>
        </div>
      </div>
      <p className="mt-1 line-clamp-2 text-[10.5px] leading-[14px] text-ink-3" title={record.reason}>
        {record.reason}
      </p>
    </li>
  );
}

/** Wars route: rival roster, war state, war actions and the readable war record. */
export function WarsPage() {
  const navigate = useNavigate();
  const [notice, setNotice] = useNotice();
  const [phase, setPhase] = useState<Phase>("loading");
  const [state, setState] = useState<DashboardState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [pressTarget, setPressTarget] = useState<RivalView | null>(null);
  const [pressBusy, setPressBusy] = useState(false);
  const [pressError, setPressError] = useState<string | null>(null);
  const [warAction, setWarAction] = useState<WarAction | null>(null);
  const [warBusy, setWarBusy] = useState(false);
  const [warError, setWarError] = useState<string | null>(null);
  const [result, setResult] = useState<{ title: string; message: string } | null>(null);

  useEffect(() => {
    let cancelled = false;
    dashboard()
      .then((next) => {
        if (cancelled) {
          return;
        }
        setState(next);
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
    setState(null);
    setPhase("loading");
    setAttempt((count) => count + 1);
  }, []);

  const openPress = useCallback((rival: RivalView) => {
    setPressError(null);
    setPressTarget(rival);
  }, []);

  const closePress = useCallback(() => {
    if (!pressBusy) {
      setPressTarget(null);
      setPressError(null);
    }
  }, [pressBusy]);

  const confirmPress = useCallback(async () => {
    if (!pressTarget) {
      return;
    }
    setPressBusy(true);
    setPressError(null);
    try {
      const result = await pressRival({ rivalId: pressTarget.id });
      setState((current) =>
        current && current.kind === "ready"
          ? { kind: "ready", dashboard: result.dashboard, load: current.load }
          : current,
      );
      setPressTarget(null);
      setNotice(result.notice.message);
    } catch (cause: unknown) {
      setPressError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setPressBusy(false);
    }
  }, [pressTarget, setNotice]);

  const openWarAction = useCallback((kind: WarActionKind, rival: RivalView) => {
    setWarError(null);
    setWarAction({ kind, rival });
  }, []);

  const closeWarAction = useCallback(() => {
    if (!warBusy) {
      setWarAction(null);
      setWarError(null);
    }
  }, [warBusy]);

  const confirmWarAction = useCallback(async () => {
    if (!warAction) {
      return;
    }
    setWarBusy(true);
    setWarError(null);
    try {
      const { kind, rival } = warAction;
      const outcome =
        kind === "declare"
          ? await declareWar({ rivalId: rival.id })
          : kind === "truce"
            ? await offerTruce({ rivalId: rival.id })
            : await demandTribute({ rivalId: rival.id });
      setState((current) =>
        current && current.kind === "ready"
          ? { kind: "ready", dashboard: outcome.dashboard, load: current.load }
          : current,
      );
      setWarAction(null);
      setResult({ title: outcome.notice.title, message: outcome.notice.message });
    } catch (cause: unknown) {
      setWarError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setWarBusy(false);
    }
  }, [warAction]);

  if (phase === "loading") {
    return (
      <div className="flex h-full items-center justify-center bg-void" role="status" aria-live="polite">
        <div className="flex flex-col items-center gap-2.5">
          <RefreshCw size={22} className="animate-spin text-gold" aria-hidden />
          <span className="text-[13px] text-ink-2">Reading the rival crews…</span>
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
              <h1 className="text-[16px] font-bold text-ink">We could not open the Wars screen</h1>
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

  if (!state || state.kind !== "ready") {
    return <Navigate to="/" replace />;
  }

  const { dashboard: view } = state;
  const rivals = view.territory.rivals;
  const warLog = view.territory.warLog;
  const wars = rivals.filter((rival) => rival.atWar).length;
  const truces = rivals.filter((rival) => rival.warState === "truce").length;

  return (
    <div className="flex h-full min-w-0 flex-col overflow-hidden bg-void">
      <DashboardTopNav view={view} activeTab="wars" onNotice={setNotice} />
      <ResourceStrip view={view} onNotice={setNotice} />

      <main className="flex min-h-0 min-w-0 flex-1 flex-col overflow-y-auto p-[10px]" aria-label="Wars">
        <div className="grid min-w-0 grid-cols-1 gap-[10px] xl:grid-cols-[minmax(0,1fr)_292px]">
          <div className="flex min-w-0 flex-col gap-[10px]">
            <section className="panel shrink-0 p-3.5" aria-label="Wars overview">
              <h1 className="flex items-center gap-2 text-[20px] font-bold leading-[26px] text-gold-bright">
                <Swords size={20} strokeWidth={2} className="text-crimson-bright" aria-hidden />
                Wars
              </h1>
              <p className="mt-1 max-w-[760px] text-[12.5px] leading-[18px] text-ink-2">
                Five rival crews hold ground in {view.world.cityName}. Declare war to unlock attacks on a rival's
                districts from District detail. Attack strength comes from your crew, guards and business protection;
                rival defence comes from its holdings. Hostile rivals counter-raid one of your districts each day.
                Offer a truce gift or demand tribute to buy time.
              </p>
              <div className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-5">
                <div className="min-w-0 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2">
                  <div className="label-caps truncate text-[9.5px] text-ink-3">Rivals</div>
                  <div className="tabular mt-0.5 text-[13px] font-bold text-crimson-text">{rivals.length}</div>
                </div>
                <div className="min-w-0 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2">
                  <div className="label-caps truncate text-[9.5px] text-ink-3">Your districts</div>
                  <div className="tabular mt-0.5 text-[13px] font-bold text-gold">
                    {view.territory.controlledDistricts}
                  </div>
                </div>
                <div className="min-w-0 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2">
                  <div className="label-caps truncate text-[9.5px] text-ink-3">At war</div>
                  <div className="tabular mt-0.5 text-[13px] font-bold text-crimson-text">{wars}</div>
                </div>
                <div className="min-w-0 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2">
                  <div className="label-caps truncate text-[9.5px] text-ink-3">Truces</div>
                  <div className="tabular mt-0.5 text-[13px] font-bold text-gold">{truces}</div>
                </div>
                <div className="min-w-0 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2">
                  <div className="label-caps truncate text-[9.5px] text-ink-3">City share</div>
                  <div className="tabular mt-0.5 text-[13px] font-bold text-cash">{view.territory.shareDisplay}</div>
                </div>
              </div>
            </section>

            <RivalsPanel
              rivals={rivals}
              onPress={openPress}
              onDeclareWar={(target) => openWarAction("declare", target)}
              onOfferTruce={(target) => openWarAction("truce", target)}
              onDemandTribute={(target) => openWarAction("tribute", target)}
            />

            <section className="panel shrink-0 p-3.5" aria-label="War record">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h2 className="flex items-center gap-1.5 text-[15px] font-bold text-gold">
                  <Swords size={16} strokeWidth={2} aria-hidden />
                  War Record
                </h2>
                <span className="text-[11px] text-ink-3">
                  {warLog.length === 0
                    ? "No war events recorded yet."
                    : `${warLog.length} recent ${warLog.length === 1 ? "event" : "events"} · newest first`}
                </span>
              </div>
              {warLog.length === 0 ? (
                <p className="mt-2 text-[12px] leading-[17px] text-ink-3">
                  Declare war, attack a rival district, or make peace to record who attacked, when, the scores, the
                  cost and the plain reason.
                </p>
              ) : (
                <ul className="mt-2.5 grid grid-cols-1 gap-2 2xl:grid-cols-2">
                  {warLog.map((record, index) => (
                    <WarRecordRow key={`${record.atTick}-${record.kind}-${index}`} record={record} />
                  ))}
                </ul>
              )}
            </section>
          </div>

          <aside className="flex min-w-0 flex-col gap-[10px]" aria-label="Wars briefing">
            <section className="panel p-3.5" aria-label="Your exposure">
              <h2 className="flex items-center gap-1.5 text-[13px] font-bold text-gold">
                <Shield size={14} strokeWidth={2} aria-hidden />
                Your Exposure
              </h2>
              {view.territory.exposure.length === 0 ? (
                <p className="mt-1.5 text-[11.5px] leading-[16px] text-ink-3">
                  Your crew holds no district yet. Claim ground on the City Map to build an exposure list.
                </p>
              ) : (
                <ol className="mt-2 space-y-1.5">
                  {view.territory.exposure.map((entry) => (
                    <li
                      key={entry.districtId}
                      className="rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2"
                      aria-label={`Exposure: ${entry.districtName}`}
                    >
                      <div className="flex items-start justify-between gap-2">
                        <button
                          type="button"
                          className="link-gold min-w-0 truncate text-left text-[11.5px]"
                          onClick={() => navigate(`/territory/${entry.districtId}`)}
                        >
                          {entry.districtName}
                        </button>
                        <span
                          className={`pill shrink-0 ${
                            entry.riskLevel === "high"
                              ? "pill-crimson"
                              : entry.riskLevel === "medium"
                                ? "pill-gold"
                                : "pill-neutral"
                          }`}
                        >
                          {entry.riskLabel}
                        </span>
                      </div>
                      <div className="mt-0.5 flex flex-wrap gap-x-2 text-[10px] text-ink-3">
                        <span>
                          Guards {entry.guards}/{entry.maxGuards}
                        </span>
                        <span>Defence {entry.defenseScore}</span>
                        {entry.topThreatRivalName ? <span>Top threat: {entry.topThreatRivalName}</span> : null}
                      </div>
                      <p className="mt-0.5 text-[10px] leading-[13px] text-ink-3">{entry.riskDetail}</p>
                    </li>
                  ))}
                </ol>
              )}
              <p className="mt-2 text-[10px] leading-[13px] text-ink-3">
                Higher risk sits on top. Hire named guard officers on a district tile or detail screen; each officer
                adds defence and a real daily wage to that district's payroll.
              </p>
            </section>

            <section className="panel p-3.5" aria-label="How pressing works">
              <h2 className="flex items-center gap-1.5 text-[13px] font-bold text-gold">
                <Shield size={14} strokeWidth={2} aria-hidden />
                How War and Pressing Work
              </h2>
              <div className="mt-2 space-y-1.5 text-[11.5px] leading-[16px] text-ink-2">
                <p>
                  <span className="font-semibold text-ink">Declare war.</span> Costs $5,000.00 and makes the rival
                  hostile. Its districts can then be attacked from District detail for $2,500.00 each.
                </p>
                <p>
                  <span className="font-semibold text-ink">Attacks.</span> One player attack per day. Attack uses your
                  crew, home guards and business protection; defence uses the rival's holdings. Outcomes are
                  repelled, softened (control and income drop) or taken.
                </p>
                <p>
                  <span className="font-semibold text-ink">Counter-raids.</span> A hostile rival may raid one of your
                  districts each day; at most one raid runs per day across all rivals. Guards and business protection
                  defend each district.
                </p>
                <p>
                  <span className="font-semibold text-ink">Last district safe.</span> No rival may take your last
                  district, pressed or not. A rival at zero districts stays alive with its cash and can rebuild.
                </p>
                <p>
                  <span className="font-semibold text-ink">Truce and tribute.</span> A truce gift of $3,000.00 stops
                  raids for 15 days if accepted. Tribute demands $2,500.00 from a weaker rival. Both have cooldowns.
                </p>
                <p>
                  <span className="font-semibold text-ink">Press.</span> Pressing costs no cash, makes the rival
                  hostile and raises its claim rate for 3 days.
                </p>
                <p>
                  <span className="font-semibold text-ink">Guards.</span> Named officers come in Rookie, Veteran and
                  Elite tiers: +25 / +40 / +60 defence, $90 / $150 / $240 per day, up to 3 per district.
                </p>
              </div>
            </section>
          </aside>
        </div>
      </main>

      {pressTarget ? (
        <PressRivalDialog
          rival={pressTarget}
          busy={pressBusy}
          error={pressError}
          onCancel={closePress}
          onConfirm={() => {
            void confirmPress();
          }}
        />
      ) : null}

      {warAction ? (
        <WarConfirmDialog
          action={warAction}
          busy={warBusy}
          error={warError}
          onCancel={closeWarAction}
          onConfirm={() => {
            void confirmWarAction();
          }}
        />
      ) : null}

      {result ? <WarResultDialog result={result} onClose={() => setResult(null)} /> : null}

      {notice ? (
        <div
          className="panel fixed bottom-4 right-4 z-40 max-w-[380px] px-3.5 py-2.5 text-[12px] leading-[17px] text-ink shadow-lg"
          role="status"
        >
          {notice}
        </div>
      ) : null}
    </div>
  );
}

/** Type helper so this file stays tied to the dashboard view shape. */
export type WarsDashboardView = DashboardView;
