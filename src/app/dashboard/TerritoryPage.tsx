import {
  ArrowLeft,
  CircleAlert,
  Crown,
  Flag,
  MapPin,
  RefreshCw,
  Shield,
  Swords,
  TrendingUp,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Navigate, useNavigate } from "react-router-dom";

import {
  claimDistrict,
  dashboard,
  hireGuard,
  type ClaimDistrictResult,
  type DashboardState,
  type DashboardView,
  type RivalView,
} from "../../lib/ipc";
import { ClaimConfirmDialog } from "./ClaimConfirmDialog";
import { RivalCrest, RivalsPanel } from "./RivalsPanel";
import { DashboardTopNav } from "./DashboardTopNav";
import { ResourceStrip } from "./ResourceStrip";
import { useNotice } from "./useNotice";

type Phase = "loading" | "ready" | "error";
type District = DashboardView["territory"]["districts"][number];

export function formatBpsPercent(bps: number): string {
  const whole = Math.floor(bps / 100);
  const tenth = Math.floor((bps % 100) / 10);
  return tenth === 0 ? `${whole}%` : `${whole}.${tenth}%`;
}

function StatTile({ label, value, valueClass, hint }: { label: string; value: string; valueClass?: string; hint?: string }) {
  return (
    <div className="min-w-0 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2" title={hint}>
      <div className="label-caps truncate text-[9.5px] text-ink-3">{label}</div>
      <div className={`tabular mt-0.5 truncate text-[13px] font-bold leading-[18px] ${valueClass ?? "text-ink"}`}>
        {value}
      </div>
    </div>
  );
}

function DistrictTile({
  district,
  controllingRival,
  onDetails,
  onClaim,
  onGuard,
  guardBusy,
}: {
  district: District;
  controllingRival?: RivalView;
  onDetails: () => void;
  onClaim: () => void;
  onGuard: () => void;
  guardBusy: boolean;
}) {
  const controlPct = Math.round(district.controlBps / 100);
  const rival = !district.controlledByPlayer && district.controllerName !== "Unclaimed";
  const tone = district.controlledByPlayer
    ? "border-gold-line bg-[linear-gradient(160deg,rgba(210,165,72,0.12)_0%,rgba(15,15,18,0.92)_48%,rgba(8,8,10,0.96)_100%)]"
    : rival
      ? "border-crimson-line bg-[linear-gradient(160deg,rgba(178,34,52,0.15)_0%,rgba(15,15,18,0.92)_46%,rgba(8,8,10,0.96)_100%)]"
      : "border-line bg-[linear-gradient(160deg,rgba(255,255,255,0.035)_0%,rgba(15,15,18,0.94)_42%,rgba(8,8,10,0.98)_100%)]";
  return (
    <section
      className={`relative flex min-w-0 flex-col rounded-[5px] border p-3 shadow-[0_1px_0_rgba(0,0,0,0.55)_inset] ${tone}`}
      aria-label={`District tile: ${district.name}`}
    >
      <span
        className={`absolute left-0 top-2 h-[calc(100%-16px)] w-[3px] rounded-r ${
          district.controlledByPlayer ? "bg-gold" : rival ? "bg-crimson-bright" : "bg-line"
        }`}
        aria-hidden
      />
      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0">
          <h3 className="truncate text-[15px] font-bold leading-[20px] text-ink" title={district.name}>
            {district.name}
          </h3>
          <div className="mt-1 flex flex-wrap items-center gap-1.5">
            <span className="pill pill-gold">{district.districtTypeLabel}</span>
            <span
              className={
                district.controlledByPlayer
                  ? "pill pill-active"
                  : rival
                    ? "pill pill-crimson"
                    : "pill pill-neutral"
              }
            >
              {district.controlledByPlayer ? "Your crew" : rival ? "Rival crew" : "Unclaimed"}
            </span>
            <span
              className={
                district.heatLevel === "crackdown" || district.heatLevel === "hot"
                  ? "pill pill-crimson"
                  : district.heatLevel === "watched"
                    ? "pill pill-gold"
                    : "pill pill-neutral"
              }
              title={`Police heat: ${district.heatLabel}. Quiet under 150 · Watched 150+ · Hot 300+ · Crackdown 600+.`}
            >
              {district.heatLabel}
            </span>
          </div>
        </div>
        <div
          className={`flex h-[36px] w-[36px] shrink-0 items-center justify-center rounded-[5px] border ${
            district.controlledByPlayer
              ? "border-gold-line bg-[rgba(210,165,72,0.12)] text-gold"
              : rival
                ? "border-crimson-line bg-[rgba(178,34,52,0.14)] text-crimson-bright"
                : "border-line bg-inset text-ink-3"
          }`}
        >
          {district.controlledByPlayer ? (
            <Crown size={17} strokeWidth={1.75} aria-hidden />
          ) : rival ? (
            <Swords
              size={18}
              strokeWidth={1.75}
              style={{ color: district.controllerCrestColor ?? controllingRival?.crestColor ?? "#b22234" }}
              aria-hidden
            />
          ) : (
            <Flag size={17} strokeWidth={1.75} aria-hidden />
          )}
        </div>
      </div>

      <p className="mt-1.5 line-clamp-2 text-[11.5px] leading-[16px] text-ink-2">{district.description}</p>

      <div className="mt-2.5 flex items-center justify-between gap-2 text-[11.5px]">
        <span className="flex min-w-0 items-center gap-1.5 font-semibold text-ink">
          {rival ? (
            <RivalCrest color={district.controllerCrestColor ?? controllingRival?.crestColor ?? "#b22234"} size={11} />
          ) : null}
          <span className="truncate">{district.controllerName}</span>
        </span>
        <span className="tabular shrink-0 font-bold text-gold">{controlPct}%</span>
      </div>
      {rival && controllingRival ? (
        <div className="mt-1 flex flex-wrap items-center gap-1 text-[10px] leading-[13px] text-ink-3">
          <span>{controllingRival.temperamentLabel}</span>
          <span aria-hidden>·</span>
          <span
            className={
              controllingRival.stance === "hostile"
                ? "font-semibold text-crimson-text"
                : controllingRival.stance === "wary"
                  ? "font-semibold text-gold"
                  : ""
            }
          >
            {controllingRival.stanceLabel} stance
          </span>
          {controllingRival.pressed ? (
            <>
              <span aria-hidden>·</span>
              <span className="font-semibold text-crimson-text">Pressed</span>
            </>
          ) : null}
        </div>
      ) : null}
      <div
        className="mt-1 h-[7px] overflow-hidden rounded-full border border-line-subtle bg-inset"
        aria-label={`${district.name} control share`}
        role="img"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={controlPct}
      >
        <span
          className={`block h-full ${
            district.controlledByPlayer
              ? "bg-[linear-gradient(90deg,#8f1d2c,#d2a548)]"
              : rival
                ? "bg-crimson-bright"
                : "bg-line"
          }`}
          style={{ width: `${Math.min(100, Math.max(0, controlPct))}%` }}
        />
      </div>

      {district.controlledByPlayer ? (
        <div
          className="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-1 text-[10px] leading-[13px] text-ink-3"
          title={district.defenseBreakdown}
        >
          <span className={district.guards > 0 ? "font-semibold text-gold" : ""}>
            Guards {district.guards}/{district.maxGuards}
          </span>
          <span aria-hidden>·</span>
          <span
            className={
              district.riskLevel === "high"
                ? "font-semibold text-crimson-text"
                : district.riskLevel === "medium"
                  ? "font-semibold text-gold"
                  : ""
            }
          >
            {district.riskLabel}
          </span>
          <span aria-hidden>·</span>
          <span>Defence {district.defenseScore}</span>
        </div>
      ) : null}

      <div className="mt-2.5 grid grid-cols-2 gap-1.5">
        <StatTile label="Claim cost" value={district.claimCostDisplay} hint="One-time claim cost" />
        <StatTile label="City share" value={district.cityShareDisplay} hint="Share of city output and influence" />
        <StatTile
          label="Opportunity"
          value={formatBpsPercent(district.opportunityBps)}
          valueClass="text-cash"
          hint="Base opportunity plus adjacency bonus"
        />
        <StatTile
          label="Adjacency"
          value={district.adjacencyBonusBps > 0 ? `+${formatBpsPercent(district.adjacencyBonusBps)}` : "None"}
          valueClass={district.adjacencyBonusBps > 0 ? "text-gold" : "text-ink-3"}
          hint={district.adjacencyLabel}
        />
      </div>

      <p className="mt-2 truncate text-[10.5px] leading-[14px] text-ink-3" title={district.adjacentNames.join(", ")}>
        Borders: {district.adjacentNames.length > 0 ? district.adjacentNames.join(", ") : "no land border"}
      </p>

      <div className="mt-2.5 flex flex-wrap items-center justify-between gap-2 border-t border-line-subtle pt-2">
        <button type="button" className="link-gold text-[11.5px]" onClick={onDetails}>
          District details →
        </button>
        <div className="flex shrink-0 flex-wrap items-center justify-end gap-1.5">
          {district.controlledByPlayer ? (
            <button
              type="button"
              className={`btn h-[28px] px-2.5 text-[11px] ${district.canGuard ? "btn-gold font-bold" : "btn-secondary"}`}
              disabled={!district.canGuard || guardBusy}
              title={district.guardBlockReason ?? "Hire a Rookie guard officer (tier 1)."}
              onClick={onGuard}
            >
              {guardBusy
                ? "Hiring…"
                : district.canGuard
                  ? `Hire ${district.guardOptions[0]?.tierLabel ?? "Rookie"} · ${district.guardOptions[0]?.hireCostDisplay ?? "$500.00"}`
                  : "Guards full"}
            </button>
          ) : null}
          {district.canClaim ? (
            <button
              type="button"
              className="btn btn-gold h-[28px] px-2.5 text-[11px] font-bold"
              onClick={onClaim}
            >
              Claim · {district.claimCostDisplay}
            </button>
          ) : (
            <button
              type="button"
              className="btn btn-secondary h-[28px] px-2.5 text-[11px]"
              disabled
              title={district.claimBlockReason ?? "This district cannot be claimed now."}
            >
              Claim
            </button>
          )}
        </div>
      </div>
      {!district.canClaim && district.claimBlockReason ? (
        <p className="mt-1 line-clamp-2 text-[10px] leading-[13px] text-ink-3">{district.claimBlockReason}</p>
      ) : null}
    </section>
  );
}

function LegendRow({ swatch, label }: { swatch: string; label: string }) {
  return (
    <div className="flex items-center gap-2 text-[11.5px] text-ink-2">
      <span className={`h-3 w-3 shrink-0 rounded-[2px] border ${swatch}`} aria-hidden />
      <span>{label}</span>
    </div>
  );
}

/** City Map route: every district tile, a legend and the claim action. */
export function TerritoryPage() {
  const navigate = useNavigate();
  const [notice, setNotice] = useNotice();
  const [phase, setPhase] = useState<Phase>("loading");
  const [state, setState] = useState<DashboardState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [claimTarget, setClaimTarget] = useState<District | null>(null);
  const [claimBusy, setClaimBusy] = useState(false);
  const [claimError, setClaimError] = useState<string | null>(null);
  const [guardBusyId, setGuardBusyId] = useState<string | null>(null);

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

  const openClaim = useCallback((district: District) => {
    setClaimError(null);
    setClaimTarget(district);
  }, []);

  const closeClaim = useCallback(() => {
    if (!claimBusy) {
      setClaimTarget(null);
      setClaimError(null);
    }
  }, [claimBusy]);

  const confirmClaim = useCallback(async () => {
    if (!claimTarget) {
      return;
    }
    setClaimBusy(true);
    setClaimError(null);
    try {
      const result: ClaimDistrictResult = await claimDistrict({ districtId: claimTarget.id });
      setState((current) =>
        current && current.kind === "ready"
          ? { kind: "ready", dashboard: result.dashboard, load: current.load }
          : current,
      );
      setClaimTarget(null);
      setNotice(result.notice.message);
    } catch (cause: unknown) {
      setClaimError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setClaimBusy(false);
    }
  }, [claimTarget, setNotice]);

  const stationGuard = useCallback(
    async (district: District) => {
      setGuardBusyId(district.id);
      try {
        const result = await hireGuard({ districtId: district.id, tier: 1 });
        setState((current) =>
          current && current.kind === "ready"
            ? { kind: "ready", dashboard: result.dashboard, load: current.load }
            : current,
        );
        setNotice(result.notice.message);
      } catch (cause: unknown) {
        setNotice(cause instanceof Error ? cause.message : String(cause));
      } finally {
        setGuardBusyId(null);
      }
    },
    [setNotice],
  );

  if (phase === "loading") {
    return (
      <div className="flex h-full items-center justify-center bg-void" role="status" aria-live="polite">
        <div className="flex flex-col items-center gap-2.5">
          <RefreshCw size={22} className="animate-spin text-gold" aria-hidden />
          <span className="text-[13px] text-ink-2">Reading the city map…</span>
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
              <h1 className="text-[16px] font-bold text-ink">We could not open the city map</h1>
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
  const { territory } = view;
  const districts = territory.districts;
  const rivals = territory.rivals;
  const playerDistricts = districts.filter((district) => district.controlledByPlayer);
  const unclaimed = districts.filter((district) => district.controllerName === "Unclaimed").length;
  const rivalDistricts = districts.length - playerDistricts.length - unclaimed;
  const totalShare = districts.reduce((sum, district) => sum + district.cityShareBps, 0);
  const territoryActivity = view.activity.filter((entry) => entry.kind === "territory");

  return (
    <div className="flex h-full min-w-0 flex-col overflow-hidden bg-void">
      <DashboardTopNav view={view} activeTab="territory" onNotice={setNotice} />
      <ResourceStrip view={view} onNotice={setNotice} />

      <main className="flex min-h-0 min-w-0 flex-1 flex-col overflow-y-auto p-[10px]" aria-label="City Map">
        <div className="grid min-w-0 grid-cols-1 gap-[10px] xl:grid-cols-[minmax(0,1fr)_292px]">
          <div className="flex min-w-0 flex-col gap-[10px]">
            <section className="panel shrink-0 p-3.5" aria-label="City map overview">
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="min-w-0">
                  <h1 className="flex items-center gap-2 text-[20px] font-bold leading-[26px] text-gold-bright">
                    <MapPin size={20} strokeWidth={2} className="text-crimson-bright" aria-hidden />
                    City Map
                  </h1>
                  <p className="mt-1 text-[12.5px] leading-[18px] text-ink-2">{territory.summary}</p>
                </div>
                <div className="flex items-center gap-2">
                  <span className="pill pill-neutral">
                    {view.world.cityName} · {territory.shareDisplay} share
                  </span>
                  <button
                    type="button"
                    className="btn btn-secondary h-[30px] px-3 text-[11.5px]"
                    onClick={() => navigate("/")}
                  >
                    <ArrowLeft size={13} strokeWidth={2} aria-hidden />
                    Dashboard
                  </button>
                </div>
              </div>
              <div className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-5">
                <StatTile label="Districts" value={String(territory.totalDistricts)} />
                <StatTile
                  label="Your crew"
                  value={String(playerDistricts.length)}
                  valueClass="text-gold"
                  hint="Districts your crew controls"
                />
                <StatTile label="Rivals" value={String(rivalDistricts)} valueClass="text-crimson-text" />
                <StatTile label="Unclaimed" value={String(unclaimed)} />
                <StatTile
                  label="City share"
                  value={`${(totalShare / 100).toFixed(1)}%`}
                  valueClass="text-cash"
                  hint="District shares add up to 100%"
                />
              </div>
            </section>

            <section
              className="relative min-w-0 rounded-[6px] border border-line bg-inset p-2.5"
              aria-label="District map"
              style={{
                backgroundImage:
                  "radial-gradient(circle at 18% 12%, rgba(210,165,72,0.08), transparent 38%), radial-gradient(circle at 84% 78%, rgba(178,34,52,0.10), transparent 42%), linear-gradient(rgba(255,255,255,0.025) 1px, transparent 1px), linear-gradient(90deg, rgba(255,255,255,0.025) 1px, transparent 1px)",
                backgroundSize: "auto, auto, 32px 32px, 32px 32px",
              }}
            >
              <div className="flex items-center justify-between gap-2 px-0.5 pb-2">
                <span className="label-caps text-[9.5px] text-gold">Vesper Bay — district tiles</span>
                <span className="text-[10.5px] text-ink-3">
                  Click a tile for details. Claim costs come from the content pack.
                </span>
              </div>
              <div className="grid grid-cols-1 gap-2.5 md:grid-cols-2">
                {districts.map((district) => (
                  <DistrictTile
                    key={district.id}
                    district={district}
                    controllingRival={
                      district.controllerRivalId
                        ? rivals.find((rival) => rival.id === district.controllerRivalId)
                        : undefined
                    }
                    onDetails={() => navigate(`/territory/${district.id}`)}
                    onClaim={() => openClaim(district)}
                    onGuard={() => {
                      void stationGuard(district);
                    }}
                    guardBusy={guardBusyId === district.id}
                  />
                ))}
              </div>
              <div className="mt-2.5 flex items-center justify-between gap-2 border-t border-line-subtle px-0.5 pt-2 text-[10.5px] text-ink-3">
                <span>
                  {districts.length} districts. Your crew controls {territory.controlledDistricts}. One claim is allowed
                  per tick.
                </span>
                <span className="tabular">Share of city: {territory.shareDisplay}</span>
              </div>
            </section>
          </div>

          <aside className="flex min-w-0 flex-col gap-[10px]" aria-label="Territory briefing">
            <section className="panel p-3.5" aria-label="Territory rules">
              <h2 className="flex items-center gap-1.5 text-[13px] font-bold text-gold">
                <Shield size={14} strokeWidth={2} aria-hidden />
                How Territory Works
              </h2>
              <div className="mt-2 space-y-1.5 text-[11.5px] leading-[16px] text-ink-2">
                <p>
                  <span className="font-semibold text-ink">Claim.</span> Pay the claim cost from your wallet through the
                  ledger to the city account. The district moves to your crew with a 100% control share.
                </p>
                <p>
                  <span className="font-semibold text-ink">One per tick.</span> You can claim one district per tick. A
                  claim on the same tick is refused with a plain reason.
                </p>
                <p>
                  <span className="font-semibold text-ink">Adjacency.</span> A district next to one your crew controls
                  gets +2.5% business opportunity per controlled bordering district, capped at +10%.
                </p>
                <p>
                  <span className="font-semibold text-ink">History.</span> Every claim is recorded in the save and on
                  the district detail screen. Claiming a rival district takes it from the rival crew.
                </p>
              </div>
            </section>

            <RivalsPanel rivals={rivals} onOpenWars={() => navigate("/wars")} />

            <section className="panel p-3.5" aria-label="Map legend">
              <h2 className="text-[13px] font-bold text-gold">Legend</h2>
              <div className="mt-2 space-y-1.5">
                <LegendRow swatch="border-gold bg-[rgba(210,165,72,0.22)]" label="Your crew controls the district" />
                <LegendRow swatch="border-crimson-bright bg-[rgba(178,34,52,0.45)]" label="Rival crew controls the district" />
                <LegendRow swatch="border-line bg-panel-raised" label="Unclaimed district" />
                <LegendRow swatch="border-gold-line bg-[rgba(210,165,72,0.10)]" label="Gold frame: claim cost and city share" />
                <LegendRow swatch="border-cash bg-[rgba(80,190,120,0.22)]" label="Cash: claim cost and income" />
              </div>
              <p className="mt-1.5 text-[10.5px] leading-[14px] text-ink-3">
                Each rival has its own crest colour on the tiles and in the Rivals panel.
              </p>
            </section>

            <section className="panel p-3.5" aria-label="Districts held">
              <h2 className="flex items-center gap-1.5 text-[13px] font-bold text-gold">
                <TrendingUp size={14} strokeWidth={2} aria-hidden />
                Your Districts
              </h2>
              {playerDistricts.length === 0 ? (
                <p className="mt-1.5 text-[11.5px] text-ink-3">Your crew holds no district yet.</p>
              ) : (
                <ul className="mt-2 space-y-1.5">
                  {playerDistricts.map((district) => (
                    <li key={district.id} className="flex items-center justify-between gap-2 text-[11.5px]">
                      <button
                        type="button"
                        className="link-gold min-w-0 truncate text-left"
                        onClick={() => navigate(`/territory/${district.id}`)}
                      >
                        {district.name}
                      </button>
                      <span className="tabular shrink-0 text-gold">
                        {Math.round(district.controlBps / 100)}%
                      </span>
                    </li>
                  ))}
                </ul>
              )}
            </section>

            <section className="panel p-3.5" aria-label="Recent territory actions">
              <h2 className="text-[13px] font-bold text-gold">Recent Territory Actions</h2>
              {territoryActivity.length === 0 ? (
                <p className="mt-1.5 text-[11.5px] leading-[16px] text-ink-3">
                  No territory actions yet. A claim appears here and in the world tick log.
                </p>
              ) : (
                <ul className="mt-2 space-y-2">
                  {territoryActivity.slice(0, 5).map((entry) => (
                    <li key={entry.id} className="rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2">
                      <div className="flex items-baseline justify-between gap-2">
                        <span className="text-[11.5px] font-semibold text-ink">{entry.title}</span>
                        <span className="shrink-0 text-[10px] text-ink-3">{entry.timeLabel}</span>
                      </div>
                      <p className="mt-0.5 text-[10.5px] leading-[14px] text-ink-3">{entry.detail}</p>
                    </li>
                  ))}
                </ul>
              )}
            </section>
          </aside>
        </div>
      </main>

      {claimTarget ? (
        <ClaimConfirmDialog
          district={claimTarget}
          busy={claimBusy}
          error={claimError}
          onCancel={closeClaim}
          onConfirm={() => {
            void confirmClaim();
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
