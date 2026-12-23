import { ArrowLeft, CircleAlert, MapPin, RefreshCw, Shield, TrendingUp } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Navigate, useNavigate } from "react-router-dom";

import { dashboard, type DashboardState, type DashboardView } from "../../lib/ipc";
import { DashboardTopNav } from "./DashboardTopNav";
import { ResourceStrip } from "./ResourceStrip";
import { useNotice } from "./useNotice";

type Phase = "loading" | "ready" | "error";
type District = DashboardView["territory"]["districts"][number];

function StatTile({ label, value, valueClass, hint }: { label: string; value: string; valueClass?: string; hint?: string }) {
  return (
    <div className="min-w-0 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2" title={hint}>
      <div className="label-caps truncate text-[9.5px] text-ink-3">{label}</div>
      <div className={`tabular mt-0.5 truncate text-[12.5px] font-bold leading-[17px] ${valueClass ?? "text-ink"}`}>
        {value}
      </div>
    </div>
  );
}

function DistrictCard({ district }: { district: District }) {
  const controlPct = Math.round(district.controlBps / 100);
  return (
    <section className="panel min-w-0 p-3.5" aria-label={`District: ${district.name}`}>
      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
            <h3 className="text-[15px] font-bold leading-[20px] text-ink">{district.name}</h3>
            <span className="pill pill-gold">{district.districtTypeLabel}</span>
            <span className={district.controlledByPlayer ? "pill pill-active" : "pill pill-neutral"}>
              {district.controllerName} · {controlPct}%
            </span>
          </div>
          <p className="mt-1 text-[12px] leading-[17px] text-ink-2">{district.description}</p>
        </div>
        <div className="flex h-[42px] w-[42px] shrink-0 items-center justify-center rounded-[5px] border border-line bg-inset">
          <MapPin size={19} strokeWidth={1.75} className={district.controlledByPlayer ? "text-gold" : "text-ink-3"} aria-hidden />
        </div>
      </div>

      <div className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-4">
        <StatTile label="Claim cost" value={district.claimCostDisplay} hint="One-time cost to claim this district" />
        <StatTile label="City share" value={district.cityShareDisplay} hint="Share of city output and influence" />
        <StatTile label="Base output" value={district.baseOutputDisplay} hint="Output per day at full control" />
        <StatTile
          label="Opportunity"
          value={`${Math.round(district.opportunityBps / 100)}%`}
          valueClass="text-cash"
          hint="Business demand in this district"
        />
      </div>

      <div className="mt-2.5 flex items-start gap-1.5 text-[11px] leading-[15px] text-ink-3">
        <Shield size={13} strokeWidth={1.75} className="mt-0.5 shrink-0" aria-hidden />
        <span>
          Borders: {district.adjacentNames.length > 0 ? district.adjacentNames.join(", ") : "no land border"}
        </span>
      </div>
    </section>
  );
}

/** Territory route: every district in the city with its type, claim cost and city share. */
export function TerritoryPage() {
  const navigate = useNavigate();
  const [notice, setNotice] = useNotice();
  const [phase, setPhase] = useState<Phase>("loading");
  const [state, setState] = useState<DashboardState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);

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
              <h1 className="text-[16px] font-bold text-ink">We could not open the districts</h1>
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
  const playerDistricts = districts.filter((district) => district.controlledByPlayer);
  const unclaimed = districts.filter((district) => district.controllerName === "Unclaimed").length;
  const totalShare = districts.reduce((sum, district) => sum + district.cityShareBps, 0);

  return (
    <div className="flex h-full min-w-0 flex-col overflow-hidden bg-void">
      <DashboardTopNav view={view} activeTab="territory" onNotice={setNotice} />
      <ResourceStrip view={view} onNotice={setNotice} />

      <main className="flex min-h-0 min-w-0 flex-1 flex-col gap-[10px] overflow-y-auto p-[10px]" aria-label="Districts">
        <section className="panel shrink-0 p-3.5" aria-label="Territory overview">
          <div className="flex flex-wrap items-start justify-between gap-3">
            <div className="min-w-0">
              <h1 className="flex items-center gap-2 text-[20px] font-bold leading-[26px] text-gold-bright">
                <MapPin size={20} strokeWidth={2} className="text-crimson-bright" aria-hidden />
                Districts
              </h1>
              <p className="mt-1 text-[12.5px] leading-[18px] text-ink-2">{territory.summary}</p>
            </div>
            <span className="pill pill-neutral">
              {view.world.cityName} · {territory.shareDisplay} share
            </span>
          </div>
          <div className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-4">
            <StatTile label="Districts" value={String(territory.totalDistricts)} hint="All districts in your city" />
            <StatTile
              label="Your crew holds"
              value={String(playerDistricts.length)}
              valueClass="text-gold"
              hint="Districts with your crew as controller"
            />
            <StatTile label="Unclaimed" value={String(unclaimed)} hint="Districts with no controller yet" />
            <StatTile
              label="City share total"
              value={`${(totalShare / 100).toFixed(1)}%`}
              valueClass="text-cash"
              hint="Shares of every district add up to 100%"
            />
          </div>
          <div className="mt-2.5 flex items-start gap-1.5 text-[11.5px] leading-[16px] text-ink-3">
            <TrendingUp size={14} strokeWidth={1.75} className="mt-0.5 shrink-0 text-gold" aria-hidden />
            <span>
              Each district lists its flavour, claim cost, city share, base output and business opportunity from the
              content pack. Your crew controls {territory.controlledDistricts} of {territory.totalDistricts} districts.
            </span>
          </div>
        </section>

        <div className="grid grid-cols-1 gap-[10px] xl:grid-cols-2 2xl:grid-cols-3">
          {districts.map((district) => (
            <DistrictCard key={district.id} district={district} />
          ))}
        </div>

        <div className="flex shrink-0 items-center justify-between gap-2">
          <span className="text-[11.5px] text-ink-3">
            {districts.length} districts in {view.world.cityName}. Claims open in a later phase; costs and shares are live
            from the content pack.
          </span>
          <button
            type="button"
            className="btn btn-secondary h-[32px] shrink-0 px-3 text-[12px]"
            onClick={() => navigate("/")}
          >
            <ArrowLeft size={14} strokeWidth={2} aria-hidden />
            Back to Dashboard
          </button>
        </div>
      </main>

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
