import { CircleAlert, RefreshCw, Shield, Swords, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Navigate, useNavigate } from "react-router-dom";

import { dashboard, pressRival, type DashboardState, type DashboardView, type RivalView } from "../../lib/ipc";
import { DashboardTopNav } from "./DashboardTopNav";
import { ResourceStrip } from "./ResourceStrip";
import { RivalCrest, RivalsPanel } from "./RivalsPanel";
import { useNotice } from "./useNotice";

type Phase = "loading" | "ready" | "error";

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

/** Wars route: the rival roster and the single "press a rival" action. */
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
                Five rival crews hold ground in {view.world.cityName}. Each in-game day one rival may claim a district it
                can afford, paying the same claim cost into the city account, while rivals with spare cash upgrade a
                business. Hostile rivals may raid one of your districts each day. Press a rival to make it hostile and
                raise its claim rate for 3 days.
              </p>
              <div className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-4">
                <div className="min-w-0 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2">
                  <div className="label-caps truncate text-[9.5px] text-ink-3">Rivals</div>
                  <div className="tabular mt-0.5 text-[13px] font-bold text-crimson-text">
                    {view.territory.rivals.length}
                  </div>
                </div>
                <div className="min-w-0 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2">
                  <div className="label-caps truncate text-[9.5px] text-ink-3">Your districts</div>
                  <div className="tabular mt-0.5 text-[13px] font-bold text-gold">
                    {view.territory.controlledDistricts}
                  </div>
                </div>
                <div className="min-w-0 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2">
                  <div className="label-caps truncate text-[9.5px] text-ink-3">Pressed now</div>
                  <div className="tabular mt-0.5 text-[13px] font-bold text-ink">
                    {view.territory.rivals.filter((rival) => rival.pressed).length}
                  </div>
                </div>
                <div className="min-w-0 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2">
                  <div className="label-caps truncate text-[9.5px] text-ink-3">City share</div>
                  <div className="tabular mt-0.5 text-[13px] font-bold text-cash">{view.territory.shareDisplay}</div>
                </div>
              </div>
            </section>

            <RivalsPanel rivals={view.territory.rivals} onPress={openPress} />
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
                Higher risk sits on top. Station guards on a district tile or detail screen
                {view.territory.exposure[0] ? ` (${view.territory.exposure[0].guardWageDisplay} per guard)` : ""} to
                raise defence.
              </p>
            </section>

            <section className="panel p-3.5" aria-label="How pressing works">
              <h2 className="flex items-center gap-1.5 text-[13px] font-bold text-gold">
                <Shield size={14} strokeWidth={2} aria-hidden />
                How Pressing Works
              </h2>
              <div className="mt-2 space-y-1.5 text-[11.5px] leading-[16px] text-ink-2">
                <p>
                  <span className="font-semibold text-ink">3 days hostile.</span> The rival becomes hostile and claims a
                  district every day, if its treasury can pay the claim cost.
                </p>
                <p>
                  <span className="font-semibold text-ink">Your districts first.</span> While pressed, the rival scores
                  your districts higher when it picks a target.
                </p>
                <p>
                  <span className="font-semibold text-ink">Hostile raids.</span> A hostile rival may raid one of your
                  districts each day. At most one raid runs per day across all rivals, and never against your last
                  district.
                </p>
                <p>
                  <span className="font-semibold text-ink">Last district safe.</span> No rival may take your last
                  district, pressed or not.
                </p>
                <p>
                  <span className="font-semibold text-ink">Guards.</span> Station guards on a district tile or detail
                  screen. Each guard costs $90.00/day and adds +25 raid defence, up to 3 per district.
                </p>
                <p>
                  <span className="font-semibold text-ink">No cash cost.</span> Pressing costs nothing and takes no
                  district by itself. A rival can be pressed again after the 3 days end.
                </p>
                <p>
                  <span className="font-semibold text-ink">One rival claim a day.</span> At most one rival may claim a
                  district on each in-game day, so the map cannot swing all at once.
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
