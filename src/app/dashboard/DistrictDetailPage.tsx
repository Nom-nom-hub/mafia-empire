import {
  ArrowLeft,
  Building2,
  CircleAlert,
  Clock,
  Crown,
  Flag,
  Home,
  MapPin,
  RefreshCw,
  Shield,
  Swords,
  TrendingUp,
  UserPlus,
  X,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Navigate, useNavigate, useParams } from "react-router-dom";

import {
  attackDistrict,
  claimDistrict,
  dashboard,
  declareWar,
  dismissGuard,
  districtDetail,
  hireGuard,
  type DashboardView,
  type DistrictDetailView,
} from "../../lib/ipc";
import { ClaimConfirmDialog } from "./ClaimConfirmDialog";
import { DashboardTopNav } from "./DashboardTopNav";
import { RivalCrest, RivalsPanel } from "./RivalsPanel";
import { formatBpsPercent } from "./TerritoryPage";
import { ResourceStrip } from "./ResourceStrip";
import { useNotice } from "./useNotice";

type Phase = "loading" | "ready" | "error";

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

function LegendRow({ swatch, label }: { swatch: string; label: string }) {
  return (
    <div className="flex items-center gap-2 text-[11.5px] text-ink-2">
      <span className={`h-3 w-3 shrink-0 rounded-[2px] border ${swatch}`} aria-hidden />
      <span>{label}</span>
    </div>
  );
}

/** District detail route: local businesses, properties, adjacency bonus and control history. */
export function DistrictDetailPage() {
  const { districtId } = useParams<{ districtId: string }>();
  const navigate = useNavigate();
  const [notice, setNotice] = useNotice();
  const [phase, setPhase] = useState<Phase>("loading");
  const [loaded, setLoaded] = useState<{ view: DashboardView; detail: DistrictDetailView } | null>(null);
  const [needsWorld, setNeedsWorld] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [claimOpen, setClaimOpen] = useState(false);
  const [claimBusy, setClaimBusy] = useState(false);
  const [claimError, setClaimError] = useState<string | null>(null);
  const [guardBusyTier, setGuardBusyTier] = useState<number | null>(null);
  const [guardBusyId, setGuardBusyId] = useState<string | null>(null);
  const [guardError, setGuardError] = useState<string | null>(null);
  const [warDialog, setWarDialog] = useState<"declare" | "attack" | null>(null);
  const [warBusy, setWarBusy] = useState(false);
  const [warError, setWarError] = useState<string | null>(null);

  const id = districtId?.trim() ?? "";

  useEffect(() => {
    let cancelled = false;
    (async () => {
      if (!id) {
        if (!cancelled) {
          setError("Unknown district: the link has no district id.");
          setPhase("error");
        }
        return;
      }
      const state = await dashboard();
      if (cancelled) {
        return;
      }
      if (state.kind !== "ready") {
        setNeedsWorld(true);
        setPhase("ready");
        return;
      }
      const detail = await districtDetail({ districtId: id });
      if (cancelled) {
        return;
      }
      setError(null);
      setNeedsWorld(false);
      setLoaded({ view: state.dashboard, detail });
      setPhase("ready");
    })().catch((cause: unknown) => {
      if (cancelled) {
        return;
      }
      setError(cause instanceof Error ? cause.message : String(cause));
      setPhase("error");
    });
    return () => {
      cancelled = true;
    };
  }, [id, attempt]);

  const retry = useCallback(() => {
    setLoaded(null);
    setError(null);
    setNeedsWorld(false);
    setPhase("loading");
    setAttempt((count) => count + 1);
  }, []);

  const openClaim = useCallback(() => {
    setClaimError(null);
    setClaimOpen(true);
  }, []);

  const closeClaim = useCallback(() => {
    if (!claimBusy) {
      setClaimOpen(false);
      setClaimError(null);
    }
  }, [claimBusy]);

  const confirmClaim = useCallback(async () => {
    if (!loaded) {
      return;
    }
    const targetId = loaded.detail.district.id;
    setClaimBusy(true);
    setClaimError(null);
    try {
      const result = await claimDistrict({ districtId: targetId });
      const fresh = await districtDetail({ districtId: targetId });
      setLoaded({ view: result.dashboard, detail: fresh });
      setClaimOpen(false);
      setNotice(result.notice.message);
    } catch (cause: unknown) {
      setClaimError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setClaimBusy(false);
    }
  }, [loaded, setNotice]);

  const hireOfficer = useCallback(
    async (tier: number) => {
      if (!loaded) {
        return;
      }
      const targetId = loaded.detail.district.id;
      setGuardBusyTier(tier);
      setGuardError(null);
      try {
        const result = await hireGuard({ districtId: targetId, tier });
        const fresh = await districtDetail({ districtId: targetId });
        setLoaded({ view: result.dashboard, detail: fresh });
        setNotice(result.notice.message);
      } catch (cause: unknown) {
        setGuardError(cause instanceof Error ? cause.message : String(cause));
      } finally {
        setGuardBusyTier(null);
      }
    },
    [loaded, setNotice],
  );

  const dismissOfficer = useCallback(
    async (guardId: string) => {
      if (!loaded) {
        return;
      }
      const targetId = loaded.detail.district.id;
      setGuardBusyId(guardId);
      setGuardError(null);
      try {
        const result = await dismissGuard({ guardId });
        const fresh = await districtDetail({ districtId: targetId });
        setLoaded({ view: result.dashboard, detail: fresh });
        setNotice(result.notice.message);
      } catch (cause: unknown) {
        setGuardError(cause instanceof Error ? cause.message : String(cause));
      } finally {
        setGuardBusyId(null);
      }
    },
    [loaded, setNotice],
  );

  const openWarDialog = useCallback((kind: "declare" | "attack") => {
    setWarError(null);
    setWarDialog(kind);
  }, []);

  const closeWarDialog = useCallback(() => {
    if (!warBusy) {
      setWarDialog(null);
      setWarError(null);
    }
  }, [warBusy]);

  const confirmWarAction = useCallback(async () => {
    if (!loaded || !warDialog) {
      return;
    }
    const targetId = loaded.detail.district.id;
    const controlling = loaded.detail.controllingRival;
    setWarBusy(true);
    setWarError(null);
    try {
      if (warDialog === "declare") {
        if (!controlling) {
          return;
        }
        const result = await declareWar({ rivalId: controlling.id });
        const fresh = await districtDetail({ districtId: targetId });
        setLoaded({ view: result.dashboard, detail: fresh });
        setNotice(result.notice.message);
      } else {
        const result = await attackDistrict({ districtId: targetId });
        const fresh = await districtDetail({ districtId: targetId });
        setLoaded({ view: result.dashboard, detail: fresh });
        setNotice(result.notice.message);
      }
      setWarDialog(null);
    } catch (cause: unknown) {
      setWarError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setWarBusy(false);
    }
  }, [loaded, warDialog, setNotice]);

  if (phase === "loading") {
    return (
      <div className="flex h-full items-center justify-center bg-void" role="status" aria-live="polite">
        <div className="flex flex-col items-center gap-2.5">
          <RefreshCw size={22} className="animate-spin text-gold" aria-hidden />
          <span className="text-[13px] text-ink-2">Reading district detail…</span>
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
            <div className="min-w-0">
              <h1 className="text-[16px] font-bold text-ink">We could not open this district</h1>
              <p className="mt-1.5 text-[12.5px] leading-[18px] text-ink-2">{error}</p>
              <div className="mt-3.5 flex gap-2">
                <button type="button" className="btn btn-secondary" onClick={retry}>
                  <RefreshCw size={14} strokeWidth={2} aria-hidden />
                  Try again
                </button>
                <button type="button" className="btn btn-secondary" onClick={() => navigate("/territory")}>
                  <ArrowLeft size={14} strokeWidth={2} aria-hidden />
                  City Map
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>
    );
  }

  if (needsWorld) {
    return <Navigate to="/" replace />;
  }

  if (!loaded) {
    return <Navigate to="/territory" replace />;
  }

  const { view, detail } = loaded;
  const { district } = detail;
  const controlPct = Math.round(district.controlBps / 100);
  const rival = !district.controlledByPlayer && district.controllerName !== "Unclaimed";
  const unclaimed = district.controllerName === "Unclaimed";
  const ownedBusinesses = detail.businesses.filter((business) => business.ownedHere).length;
  const ownedProperties = detail.properties.filter((property) => property.ownedHere).length;

  return (
    <div className="flex h-full min-w-0 flex-col overflow-hidden bg-void">
      <DashboardTopNav view={view} activeTab="territory" onNotice={setNotice} />
      <ResourceStrip view={view} onNotice={setNotice} />

      <main className="flex min-h-0 min-w-0 flex-1 flex-col overflow-y-auto p-[10px]" aria-label="District detail">
        <div className="grid min-w-0 grid-cols-1 gap-[10px] xl:grid-cols-[minmax(0,1fr)_292px]">
          <div className="flex min-w-0 flex-col gap-[10px]">
            <section className="panel shrink-0 p-3.5" aria-label="District overview">
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="min-w-0">
                  <button
                    type="button"
                    className="link-gold mb-1.5 inline-flex items-center gap-1 text-[11.5px]"
                    onClick={() => navigate("/territory")}
                  >
                    <ArrowLeft size={12} strokeWidth={2} aria-hidden />
                    City Map
                  </button>
                  <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
                    <h1 className="flex items-center gap-2 text-[20px] font-bold leading-[26px] text-gold-bright">
                      <MapPin size={20} strokeWidth={2} className="text-crimson-bright" aria-hidden />
                      {district.name}
                    </h1>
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
                  <p className="mt-1 max-w-[760px] text-[12.5px] leading-[18px] text-ink-2">{district.description}</p>
                </div>
                <div className="flex shrink-0 flex-col items-end gap-1">
                  {district.canClaim ? (
                    <button
                      type="button"
                      className="btn btn-gold h-[34px] px-3.5 text-[12px] font-bold"
                      onClick={openClaim}
                    >
                      Claim · {district.claimCostDisplay}
                    </button>
                  ) : (
                    <button
                      type="button"
                      className="btn btn-secondary h-[34px] px-3.5 text-[12px]"
                      disabled
                      title={district.claimBlockReason ?? "This district cannot be claimed now."}
                    >
                      Claim
                    </button>
                  )}
                  {!district.canClaim && district.claimBlockReason ? (
                    <span className="max-w-[240px] text-right text-[10px] leading-[13px] text-ink-3">
                      {district.claimBlockReason}
                    </span>
                  ) : null}
                </div>
              </div>

              <div className="mt-3 rounded-[5px] border border-line-subtle bg-inset/70 px-3 py-2">
                <div className="flex items-center justify-between gap-2 text-[11.5px]">
                  <span className="flex items-center gap-1.5 font-semibold text-ink">
                    {district.controlledByPlayer ? (
                      <Crown size={13} strokeWidth={2} className="text-gold" aria-hidden />
                    ) : rival ? (
                      <RivalCrest
                        color={district.controllerCrestColor ?? detail.controllingRival?.crestColor ?? "#b22234"}
                        size={13}
                      />
                    ) : (
                      <Flag size={13} strokeWidth={2} className="text-ink-3" aria-hidden />
                    )}
                    {district.controllerName}
                  </span>
                  <span className="tabular font-bold text-gold">{controlPct}% control</span>
                </div>
                <div
                  className="mt-1.5 h-[8px] overflow-hidden rounded-full border border-line-subtle bg-void"
                  role="img"
                  aria-label={`${district.name} control share`}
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
                {detail.controllingRival ? (
                  <p className="mt-2 text-[10.5px] leading-[14px] text-ink-3">
                    <span className="font-semibold text-ink">{detail.controllingRival.name}</span> ·{" "}
                    {detail.controllingRival.temperamentLabel} · prefers{" "}
                    {detail.controllingRival.preferredDistrictTypeLabel} · {detail.controllingRival.stanceLabel} stance
                    {detail.controllingRival.pressed ? " · pressed" : ""}. {detail.controllingRival.stanceDetail}
                  </p>
                ) : null}
              </div>

              <div className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-3 2xl:grid-cols-6">
                <StatTile label="Control share" value={`${controlPct}%`} valueClass="text-gold" />
                <StatTile label="Claim cost" value={district.claimCostDisplay} />
                <StatTile label="City share" value={district.cityShareDisplay} />
                <StatTile label="Base output" value={district.baseOutputDisplay} />
                <StatTile label="Base opportunity" value={formatBpsPercent(district.baseOpportunityBps)} />
                <StatTile
                  label="Effective opportunity"
                  value={formatBpsPercent(district.opportunityBps)}
                  valueClass="text-cash"
                  hint="Base opportunity plus adjacency bonus"
                />
              </div>

              <p className="mt-2.5 flex items-start gap-1.5 text-[11px] leading-[15px] text-ink-3">
                <Shield size={13} strokeWidth={1.75} className="mt-0.5 shrink-0" aria-hidden />
                <span>
                  Borders: {district.adjacentNames.length > 0 ? district.adjacentNames.join(", ") : "no land border"}.
                  Claim cost is paid once from your wallet through the ledger to the city account.
                </span>
              </p>
            </section>

            <section className="panel-gold shrink-0 p-3.5" aria-label="Adjacency effect">
              <div className="flex flex-wrap items-start justify-between gap-2">
                <div>
                  <h2 className="flex items-center gap-1.5 text-[15px] font-bold text-gold-bright">
                    <TrendingUp size={16} strokeWidth={2} aria-hidden />
                    Adjacency Effect
                  </h2>
                  <p className="mt-1 max-w-[720px] text-[12.5px] font-semibold leading-[18px] text-ink">
                    {district.adjacencyLabel}
                  </p>
                </div>
                <span className="pill pill-gold">
                  {district.adjacencyBonusBps > 0
                    ? `+${formatBpsPercent(district.adjacencyBonusBps)} opportunity`
                    : "No bonus"}
                </span>
              </div>
              <div className="mt-2.5 grid grid-cols-1 gap-2 sm:grid-cols-3">
                <StatTile label="Base opportunity" value={formatBpsPercent(district.baseOpportunityBps)} />
                <StatTile
                  label="Adjacency bonus"
                  value={`+${formatBpsPercent(district.adjacencyBonusBps)}`}
                  valueClass={district.adjacencyBonusBps > 0 ? "text-gold" : "text-ink-3"}
                />
                <StatTile
                  label="Effective opportunity"
                  value={formatBpsPercent(district.opportunityBps)}
                  valueClass="text-cash"
                />
              </div>
              <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
                <span className="label-caps text-[9.5px] text-ink-3">Controlled borders:</span>
                {district.adjacentControlledNames.length === 0 ? (
                  <span className="text-[11px] text-ink-3">none</span>
                ) : (
                  district.adjacentControlledNames.map((name) => (
                    <span key={name} className="pill pill-active">
                      {name}
                    </span>
                  ))
                )}
              </div>
              <p className="mt-2 text-[10.5px] leading-[14px] text-ink-3">
                Each bordering district your crew controls adds +2.5% business opportunity here, capped at +10%. The
                bonus applies to demand-sensitive businesses in this district and refreshes when control changes.
              </p>
            </section>

            <section className="panel shrink-0 p-3.5" aria-label="District businesses">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h2 className="flex items-center gap-1.5 text-[15px] font-bold text-gold">
                  <Building2 size={16} strokeWidth={2} aria-hidden />
                  Businesses in this District
                </h2>
                <span className="text-[11px] text-ink-3">
                  {detail.businesses.length} listed · {ownedBusinesses} owned by your crew here
                </span>
              </div>
              {detail.businesses.length === 0 ? (
                <p className="mt-2 text-[12px] text-ink-3">No business in the pack can open in this district type.</p>
              ) : (
                <div className="mt-2.5 grid grid-cols-1 gap-2 md:grid-cols-2">
                  {detail.businesses.map((business) => (
                    <section
                      key={business.defId}
                      className="flex min-w-0 items-center justify-between gap-2 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2"
                      aria-label={`District business: ${business.name}`}
                    >
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-1.5">
                          <span className="truncate text-[12.5px] font-semibold text-ink">{business.name}</span>
                          <span className="pill pill-neutral">{business.industryLabel}</span>
                          {business.ownedHere ? <span className="pill pill-active">Owned here</span> : null}
                        </div>
                        <div className="mt-0.5 text-[10.5px] text-ink-3">
                          {business.minRankLabel} or higher · {business.priceDisplay}
                        </div>
                      </div>
                      <button
                        type="button"
                        className="link-gold shrink-0 text-[11px]"
                        onClick={() => navigate("/businesses")}
                      >
                        Manage →
                      </button>
                    </section>
                  ))}
                </div>
              )}
            </section>

            <section className="panel shrink-0 p-3.5" aria-label="District properties">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h2 className="flex items-center gap-1.5 text-[15px] font-bold text-gold">
                  <Home size={16} strokeWidth={2} aria-hidden />
                  Properties in this District
                </h2>
                <span className="text-[11px] text-ink-3">
                  {detail.properties.length} listed · {ownedProperties} owned by your crew here
                </span>
              </div>
              {detail.properties.length === 0 ? (
                <p className="mt-2 text-[12px] text-ink-3">No property in the pack can sit in this district type.</p>
              ) : (
                <div className="mt-2.5 grid grid-cols-1 gap-2 md:grid-cols-2">
                  {detail.properties.map((property) => (
                    <section
                      key={property.defId}
                      className="flex min-w-0 items-center justify-between gap-2 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2"
                      aria-label={`District property: ${property.name}`}
                    >
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-1.5">
                          <span className="truncate text-[12.5px] font-semibold text-ink">{property.name}</span>
                          <span className="pill pill-neutral">{property.classLabel}</span>
                          {property.ownedHere ? <span className="pill pill-active">Owned here</span> : null}
                        </div>
                        <div className="mt-0.5 flex flex-wrap gap-x-2 text-[10.5px] text-ink-3">
                          <span>{property.priceDisplay}</span>
                          <span className={property.incomeDisplay === "No income" ? "" : "text-cash"}>
                            {property.incomeDisplay}
                          </span>
                        </div>
                      </div>
                      <button
                        type="button"
                        className="link-gold shrink-0 text-[11px]"
                        onClick={() => navigate("/properties")}
                      >
                        Open →
                      </button>
                    </section>
                  ))}
                </div>
              )}
            </section>

            <section className="panel shrink-0 p-3.5" aria-label="Control history">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h2 className="flex items-center gap-1.5 text-[15px] font-bold text-gold">
                  <Clock size={16} strokeWidth={2} aria-hidden />
                  Control History
                </h2>
                <span className="text-[11px] text-ink-3">{detail.historySummary}</span>
              </div>
              {detail.history.length === 0 ? (
                <p className="mt-2 text-[12px] leading-[17px] text-ink-3">
                  No control changes recorded yet. A claim records who held the district before, who holds it now, the
                  cost and the tick.
                </p>
              ) : (
                <ul className="mt-2.5 space-y-2">
                  {detail.history.map((entry, index) => (
                    <li
                      key={`${entry.atTick}-${index}`}
                      className="flex flex-wrap items-center justify-between gap-2 rounded-[5px] border border-line-subtle bg-inset/70 px-3 py-2"
                      aria-label="District history entry"
                    >
                      <div className="min-w-0">
                        <div className="text-[12px] font-semibold text-ink">
                          {entry.fromController} → {entry.toController}
                        </div>
                        <div className="mt-0.5 text-[10.5px] text-ink-3">
                          {entry.costDisplay === "$0.00"
                            ? "Taken by raid"
                            : `Claim paid ${entry.costDisplay}`}{" "}
                          · tick {entry.atTick}
                        </div>
                      </div>
                      <span className="shrink-0 text-[10.5px] text-ink-3">{entry.timeLabel}</span>
                    </li>
                  ))}
                </ul>
              )}
            </section>
          </div>

          <aside className="flex min-w-0 flex-col gap-[10px]" aria-label="District briefing">
            <section className="panel p-3.5" aria-label="District guards">
              <h2 className="flex items-center gap-1.5 text-[13px] font-bold text-gold">
                <Shield size={14} strokeWidth={2} aria-hidden />
                Guards & Raid Defence
              </h2>
              <dl className="mt-2 space-y-1.5 text-[11.5px]">
                <div className="flex justify-between gap-2">
                  <dt className="text-ink-3">Guard posts</dt>
                  <dd className="tabular font-semibold text-ink">
                    {district.guards} of {district.maxGuards}
                  </dd>
                </div>
                <div className="flex justify-between gap-2">
                  <dt className="text-ink-3">Daily payroll</dt>
                  <dd className="tabular font-semibold text-ink">{district.guardWageDisplay}</dd>
                </div>
                <div className="flex justify-between gap-2">
                  <dt className="text-ink-3">Raid defence</dt>
                  <dd className="tabular font-semibold text-ink">{district.defenseScore}</dd>
                </div>
                <div className="flex justify-between gap-2">
                  <dt className="text-ink-3">Raid risk</dt>
                  <dd
                    className={`font-semibold ${
                      district.riskLevel === "high"
                        ? "text-crimson-text"
                        : district.riskLevel === "medium"
                          ? "text-gold"
                          : "text-ink"
                    }`}
                  >
                    {district.riskLabel}
                  </dd>
                </div>
              </dl>
              <p className="mt-2 text-[10.5px] leading-[14px] text-ink-3">{district.defenseBreakdown}</p>
              <p className="mt-1 text-[10.5px] leading-[14px] text-ink-3">{district.riskDetail}</p>
              {district.controlledByPlayer ? (
                <>
                  <div className="mt-2.5 border-t border-line-subtle pt-2">
                    <div className="label-caps text-[9.5px] text-gold">Guard roster</div>
                    <p className="mt-1 text-[10.5px] leading-[14px] text-ink-3">{detail.guardRosterSummary}</p>
                    {detail.guardOfficers.length > 0 ? (
                      <ul className="mt-1.5 space-y-1.5" aria-label="Guard officer roster">
                        {detail.guardOfficers.map((officer) => (
                          <li
                            key={officer.id}
                            aria-label={`Guard officer: ${officer.name}`}
                            className="flex items-start justify-between gap-2 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2"
                          >
                            <div className="min-w-0">
                              <div className="flex flex-wrap items-center gap-1.5">
                                <span className="truncate text-[11.5px] font-semibold text-ink">{officer.name}</span>
                                <span className="pill pill-gold">{officer.tierLabel}</span>
                              </div>
                              <div className="mt-0.5 text-[10px] text-ink-3">
                                +{officer.defenseBonus} defence · {officer.wageDisplay} wage · hired{" "}
                                {officer.hiredTimeLabel}
                              </div>
                            </div>
                            <button
                              type="button"
                              className="btn btn-secondary h-[24px] shrink-0 px-2 text-[10px]"
                              disabled={guardBusyId === officer.id}
                              aria-label={`Dismiss ${officer.name}`}
                              onClick={() => {
                                void dismissOfficer(officer.id);
                              }}
                            >
                              {guardBusyId === officer.id ? "Dismissing…" : "Dismiss"}
                            </button>
                          </li>
                        ))}
                      </ul>
                    ) : null}
                  </div>
                  <div className="mt-2.5 border-t border-line-subtle pt-2">
                    <div className="label-caps text-[9.5px] text-gold">Hire a guard officer</div>
                    <div className="mt-1.5 space-y-1.5">
                      {district.guardOptions.map((option) => (
                        <button
                          key={option.tier}
                          type="button"
                          className={`btn h-[32px] w-full justify-between gap-2 px-2.5 text-[11px] ${
                            district.canGuard ? "btn-gold font-bold" : "btn-secondary"
                          }`}
                          disabled={!district.canGuard || guardBusyTier !== null}
                          title={district.guardBlockReason ?? `${option.tierLabel}: +${option.defenseBonus} defence, ${option.wageDisplay} wage.`}
                          onClick={() => {
                            void hireOfficer(option.tier);
                          }}
                        >
                          <span className="flex items-center gap-1.5">
                            <UserPlus size={13} strokeWidth={2} aria-hidden />
                            {guardBusyTier === option.tier ? "Hiring…" : `${option.tierLabel} · ${option.hireCostDisplay}`}
                          </span>
                          <span className="shrink-0 text-[10px] font-normal opacity-80">
                            +{option.defenseBonus} def · {option.wageDisplay}
                          </span>
                        </button>
                      ))}
                    </div>
                    {!district.canGuard && district.guardBlockReason ? (
                      <p className="mt-1.5 text-[10.5px] leading-[14px] text-ink-3">{district.guardBlockReason}</p>
                    ) : null}
                  </div>
                </>
              ) : (
                <p className="mt-2 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2 text-[10.5px] leading-[14px] text-ink-3">
                  {district.guardBlockReason ?? "You can only station guards in a district your crew controls."}
                </p>
              )}
              {guardError ? (
                <div
                  className="mt-2 flex items-start gap-2 rounded-[5px] border border-crimson-line bg-[rgba(178,34,52,0.12)] px-2.5 py-2 text-[11px] leading-[15px] text-crimson-text"
                  role="alert"
                >
                  <CircleAlert size={13} strokeWidth={2} className="mt-0.5 shrink-0" aria-hidden />
                  <span>{guardError}</span>
                </div>
              ) : null}
            </section>

            {detail.controllingRival ? (
              (() => {
                const holder = detail.controllingRival;
                const truceBlocks = holder.truceDaysLeft > 0;
                return (
                  <section className="panel-gold p-3.5" aria-label="War room">
                    <h2 className="flex items-center gap-1.5 text-[13px] font-bold text-gold-bright">
                      <Swords size={14} strokeWidth={2} aria-hidden />
                      War Room
                    </h2>
                    <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
                      <RivalCrest color={holder.crestColor} size={13} />
                      <span className="text-[11.5px] font-semibold text-ink">{holder.name}</span>
                      <span className={`pill ${holder.stance === "hostile" || holder.stance === "broken" ? "pill-crimson" : holder.stance === "wary" ? "pill-gold" : "pill-neutral"}`}>
                        {holder.stanceLabel}
                      </span>
                      <span className={`pill ${holder.warState === "war" ? "pill-crimson" : holder.warState === "truce" ? "pill-gold" : "pill-neutral"}`}>
                        {holder.warStateLabel}
                      </span>
                    </div>
                    <p className="mt-1.5 text-[10.5px] leading-[14px] text-ink-3">{holder.nextAction}</p>
                    {holder.incomePenaltyLabel ? (
                      <p className="mt-1 text-[10.5px] font-semibold leading-[14px] text-gold">{holder.incomePenaltyLabel}</p>
                    ) : null}
                    <p className="mt-2 text-[10px] leading-[13px] text-ink-3">
                      Attack strength comes from your crew, home guards and business protection. Defence comes from this
                      rival's holdings, businesses and control. Outcomes are deterministic: repelled, softened (control
                      and income drop) or taken.
                    </p>
                    {!holder.atWar ? (
                      <div className="mt-2.5">
                        <button
                          type="button"
                          className={`btn h-[32px] w-full justify-center px-3 text-[12px] ${holder.canDeclareWar ? "btn-gold font-bold" : "btn-secondary"}`}
                          disabled={!holder.canDeclareWar}
                          title={holder.declareWarBlockReason ?? `Declare war for ${holder.declareWarCostDisplay}.`}
                          onClick={() => openWarDialog("declare")}
                        >
                          Declare war · {holder.declareWarCostDisplay}
                        </button>
                        {!holder.canDeclareWar && holder.declareWarBlockReason ? (
                          <p className="mt-1.5 text-[10.5px] leading-[14px] text-ink-3">{holder.declareWarBlockReason}</p>
                        ) : (
                          <p className="mt-1.5 text-[10.5px] leading-[14px] text-ink-3">
                            Declaring war costs {holder.declareWarCostDisplay} once and unlocks attacks on this rival's
                            districts for $2,500.00 each.
                          </p>
                        )}
                      </div>
                    ) : (
                      <div className="mt-2.5">
                        <button
                          type="button"
                          className={`btn h-[32px] w-full justify-center px-3 text-[12px] ${!truceBlocks ? "btn-gold font-bold" : "btn-secondary"}`}
                          disabled={truceBlocks}
                          title={
                            truceBlocks
                              ? `A truce with ${holder.name} runs for ${holder.truceDaysLeft} more day(s).`
                              : "Attack this district for $2,500.00. One attack per day."
                          }
                          onClick={() => openWarDialog("attack")}
                        >
                          <Swords size={13} strokeWidth={2} aria-hidden />
                          {truceBlocks ? "Truce blocks attacks" : "Attack district · $2,500.00"}
                        </button>
                        <p className="mt-1.5 text-[10.5px] leading-[14px] text-ink-3">
                          {truceBlocks
                            ? `Truce holds for ${holder.truceDaysLeft} more day(s). Attacks and raids are paused.`
                            : "One player attack is allowed per day across all rivals. A repelled attack costs the fee and changes nothing."}
                        </p>
                      </div>
                    )}
                  </section>
                );
              })()
            ) : null}

            <section className="panel p-3.5" aria-label="District brief">
              <h2 className="text-[13px] font-bold text-gold">District Brief</h2>
              <dl className="mt-2 space-y-1.5 text-[11.5px]">
                <div className="flex justify-between gap-2">
                  <dt className="text-ink-3">Type</dt>
                  <dd className="font-semibold text-ink">{district.districtTypeLabel}</dd>
                </div>
                <div className="flex justify-between gap-2">
                  <dt className="text-ink-3">Police heat</dt>
                  <dd
                    className={`text-right font-semibold ${
                      district.heatLevel === "crackdown" || district.heatLevel === "hot"
                        ? "text-crimson-text"
                        : district.heatLevel === "watched"
                          ? "text-gold"
                          : "text-ink"
                    }`}
                    title="Quiet under 150 · Watched 150+ · Hot 300+ opens an investigation · Crackdown 600+"
                  >
                    {district.heatLabel}
                    <span className="block text-[10px] font-normal text-ink-3">
                      Quiet &lt;150 · Watched 150+ · Hot 300+ · Crackdown 600+
                    </span>
                  </dd>
                </div>
                <div className="flex justify-between gap-2">
                  <dt className="text-ink-3">Controller</dt>
                  <dd className={`font-semibold ${district.controlledByPlayer ? "text-gold" : rival ? "text-crimson-text" : "text-ink-3"}`}>
                    {district.controllerName}
                  </dd>
                </div>
                {detail.controllingRival ? (
                  <div className="flex justify-between gap-2">
                    <dt className="text-ink-3">Rival stance</dt>
                    <dd className="text-right font-semibold text-ink">
                      {detail.controllingRival.stanceLabel}
                      {detail.controllingRival.pressed ? " · pressed" : ""}
                    </dd>
                  </div>
                ) : null}
                <div className="flex justify-between gap-2">
                  <dt className="text-ink-3">Control share</dt>
                  <dd className="tabular font-semibold text-ink">{controlPct}%</dd>
                </div>
                <div className="flex justify-between gap-2">
                  <dt className="text-ink-3">City share</dt>
                  <dd className="tabular font-semibold text-cash">{district.cityShareDisplay}</dd>
                </div>
                <div className="flex justify-between gap-2">
                  <dt className="text-ink-3">Unclaimed</dt>
                  <dd className="font-semibold text-ink">{unclaimed ? "Yes" : "No"}</dd>
                </div>
              </dl>
              {district.canClaim ? (
                <button
                  type="button"
                  className="btn btn-gold mt-3 h-[32px] w-full justify-center px-3 text-[12px] font-bold"
                  onClick={openClaim}
                >
                  Claim for {district.claimCostDisplay}
                </button>
              ) : (
                <p className="mt-3 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2 text-[10.5px] leading-[14px] text-ink-3">
                  {district.claimBlockReason ?? "This district cannot be claimed now."}
                </p>
              )}
            </section>

            <RivalsPanel
              rivals={detail.rivals}
              highlightRivalId={detail.controllingRival?.id ?? null}
              onOpenWars={() => navigate("/wars")}
            />

            <section className="panel p-3.5" aria-label="District claim rules">
              <h2 className="flex items-center gap-1.5 text-[13px] font-bold text-gold">
                <Shield size={14} strokeWidth={2} aria-hidden />
                Claim Rules
              </h2>
              <div className="mt-2 space-y-1.5 text-[11.5px] leading-[16px] text-ink-2">
                <p>Claim cost is paid from your wallet through the ledger to the city account.</p>
                <p>A claimed district moves to your crew with a 100% control share.</p>
                <p>One district claim is allowed per tick. The engine refuses a second claim with a plain reason.</p>
                <p>Control changes are saved in the save and listed under Control History.</p>
              </div>
            </section>

            <section className="panel p-3.5" aria-label="District legend">
              <h2 className="text-[13px] font-bold text-gold">Legend</h2>
              <div className="mt-2 space-y-1.5">
                <LegendRow swatch="border-gold bg-[rgba(210,165,72,0.22)]" label="Your crew controls the district" />
                <LegendRow swatch="border-crimson-bright bg-[rgba(178,34,52,0.45)]" label="Rival crew controls the district" />
                <LegendRow swatch="border-line bg-panel-raised" label="Unclaimed district" />
                <LegendRow swatch="border-cash bg-[rgba(80,190,120,0.22)]" label="Cash: claim cost and income" />
              </div>
            </section>
          </aside>
        </div>
      </main>

      {warDialog ? (
        (() => {
          const holder = detail.controllingRival;
          const declaring = warDialog === "declare";
          return (
            <div
              className="fixed inset-0 z-50 flex items-center justify-center bg-[rgba(0,0,0,0.72)] p-4"
              role="presentation"
              onClick={() => {
                if (!warBusy) {
                  closeWarDialog();
                }
              }}
            >
              <div
                className="panel-gold w-full max-w-[480px] p-4"
                role="dialog"
                aria-modal="true"
                aria-label={declaring ? "Confirm declaring war" : "Confirm attack"}
                onClick={(event) => event.stopPropagation()}
              >
                <div className="flex items-start justify-between gap-3">
                  <h2 className="text-[17px] font-bold leading-[22px] text-gold-bright">
                    {declaring ? `Declare war on ${holder?.name ?? "this rival"}?` : `Attack ${district.name}?`}
                  </h2>
                  <button
                    type="button"
                    className="icon-btn h-7 w-7"
                    aria-label="Close war dialog"
                    disabled={warBusy}
                    onClick={closeWarDialog}
                  >
                    <X size={15} strokeWidth={2} aria-hidden />
                  </button>
                </div>
                <div className="mt-3 rounded-[5px] border border-crimson-line bg-[rgba(178,34,52,0.10)] px-3 py-2.5">
                  <div className="label-caps text-[9.5px] text-crimson-text">Cost and consequence</div>
                  <ul className="mt-1 space-y-1 text-[11.5px] leading-[16px] text-ink-2">
                    {declaring ? (
                      <>
                        <li>· Pay {holder?.declareWarCostDisplay ?? "$5,000.00"} from your wallet through the ledger.</li>
                        <li>· {holder?.name ?? "The rival"} becomes hostile and may counter-raid one of your districts each day.</li>
                        <li>· Attacks on this rival's districts unlock for $2,500.00 each, one per day.</li>
                        <li>· No rival can ever take your last district.</li>
                      </>
                    ) : (
                      <>
                        <li>· Pay $2,500.00 from your wallet through the ledger.</li>
                        <li>· Attack uses your crew, home guards and business protection; defence comes from {holder?.name ?? "the rival"}'s holdings.</li>
                        <li>· Repelled: no change. Softened: control and income drop. Taken: the district becomes yours.</li>
                        <li>· One player attack per day. A truce blocks attacks.</li>
                      </>
                    )}
                  </ul>
                </div>
                {warError ? (
                  <div
                    className="mt-2.5 flex items-start gap-2 rounded-[5px] border border-crimson-line bg-[rgba(178,34,52,0.12)] px-2.5 py-2 text-[11.5px] leading-[16px] text-crimson-text"
                    role="alert"
                  >
                    <CircleAlert size={14} strokeWidth={2} className="mt-0.5 shrink-0" aria-hidden />
                    <span>{warError}</span>
                  </div>
                ) : null}
                <div className="mt-3.5 flex justify-end gap-2">
                  <button
                    type="button"
                    className="btn btn-secondary h-[34px] px-3.5 text-[12px]"
                    disabled={warBusy}
                    onClick={closeWarDialog}
                  >
                    Cancel
                  </button>
                  <button
                    type="button"
                    className="btn btn-gold h-[34px] px-3.5 text-[12px] font-bold"
                    disabled={warBusy}
                    onClick={() => {
                      void confirmWarAction();
                    }}
                  >
                    {warBusy
                      ? declaring
                        ? "Declaring war…"
                        : "Attacking…"
                      : declaring
                        ? `Declare war · ${holder?.declareWarCostDisplay ?? "$5,000.00"}`
                        : "Attack · $2,500.00"}
                  </button>
                </div>
              </div>
            </div>
          );
        })()
      ) : null}

      {claimOpen ? (
        <ClaimConfirmDialog
          district={district}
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
