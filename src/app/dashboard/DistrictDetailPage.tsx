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
  TrendingUp,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Navigate, useNavigate, useParams } from "react-router-dom";

import {
  claimDistrict,
  dashboard,
  districtDetail,
  guardDistrict,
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
  const [guardBusy, setGuardBusy] = useState(false);
  const [guardError, setGuardError] = useState<string | null>(null);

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

  const stationGuard = useCallback(async () => {
    if (!loaded) {
      return;
    }
    const targetId = loaded.detail.district.id;
    setGuardBusy(true);
    setGuardError(null);
    try {
      const result = await guardDistrict({ districtId: targetId });
      const fresh = await districtDetail({ districtId: targetId });
      setLoaded({ view: result.dashboard, detail: fresh });
      setNotice(result.notice.message);
    } catch (cause: unknown) {
      setGuardError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setGuardBusy(false);
    }
  }, [loaded, setNotice]);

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
                  <dt className="text-ink-3">Daily wage</dt>
                  <dd className="tabular font-semibold text-ink">{district.guardWageDisplay} per guard</dd>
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
                  <button
                    type="button"
                    className={`btn mt-2.5 h-[32px] w-full justify-center px-3 text-[12px] ${
                      district.canGuard ? "btn-gold font-bold" : "btn-secondary"
                    }`}
                    disabled={!district.canGuard || guardBusy}
                    title={district.guardBlockReason ?? district.defenseBreakdown}
                    onClick={() => {
                      void stationGuard();
                    }}
                  >
                    {guardBusy
                      ? "Stationing guard…"
                      : district.canGuard
                        ? `Station guard · ${district.guardWageDisplay}`
                        : "Guards full"}
                  </button>
                  {!district.canGuard && district.guardBlockReason ? (
                    <p className="mt-1.5 text-[10.5px] leading-[14px] text-ink-3">{district.guardBlockReason}</p>
                  ) : null}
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

            <section className="panel p-3.5" aria-label="District brief">
              <h2 className="text-[13px] font-bold text-gold">District Brief</h2>
              <dl className="mt-2 space-y-1.5 text-[11.5px]">
                <div className="flex justify-between gap-2">
                  <dt className="text-ink-3">Type</dt>
                  <dd className="font-semibold text-ink">{district.districtTypeLabel}</dd>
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
