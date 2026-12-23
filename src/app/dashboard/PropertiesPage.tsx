import {
  ArrowLeft,
  Briefcase,
  Building2,
  CheckCircle2,
  CircleAlert,
  HandCoins,
  Home,
  KeyRound,
  RefreshCw,
  Wallet,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Navigate, useNavigate } from "react-router-dom";

import {
  buyProperty,
  collectIncome,
  endPropertyLease,
  leaseProperty,
  properties as fetchProperties,
  sellProperty,
  type BuyPropertyResult,
  type CollectNotice,
  type PropertiesScreen,
  type PropertyActionResult,
  type PropertyListingView,
  type PropertyManageView,
} from "../../lib/ipc";
import { DashboardTopNav } from "./DashboardTopNav";
import { ResourceStrip } from "./ResourceStrip";
import { useNotice } from "./useNotice";

type Phase = "loading" | "ready" | "error";

type ReadyScreen = Extract<PropertiesScreen, { kind: "ready" }>;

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

function ListingCard({
  listing,
  busy,
  onBuy,
}: {
  listing: PropertyListingView;
  busy: boolean;
  onBuy: () => void;
}) {
  const selectedDistrict = listing.districts.find((district) => district.selected);
  return (
    <section className="panel shrink-0 p-3.5" aria-label={`Property listing: ${listing.name}`}>
      <div className="flex items-start gap-3">
        <div className="flex h-[54px] w-[54px] shrink-0 items-center justify-center rounded-[5px] border border-line bg-inset">
          <Building2 size={22} strokeWidth={1.75} className={listing.paysIncome ? "text-gold" : "text-ink-3"} aria-hidden />
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
            <h3 className="text-[15px] font-bold leading-[20px] text-ink">{listing.name}</h3>
            <span className="pill pill-gold">{listing.classLabel}</span>
            {listing.ownedCount > 0 ? (
              <span className="pill pill-active">Owned ×{listing.ownedCount}</span>
            ) : null}
            {listing.paysIncome ? (
              <span className="pill pill-neutral">{listing.districtTypesLabel}</span>
            ) : (
              <span className="pill pill-neutral">Asset · no income</span>
            )}
          </div>
          <p className="mt-0.5 text-[12px] leading-[17px] text-ink-2">{listing.description}</p>
          <div className="mt-1.5 flex flex-wrap items-baseline gap-x-3 gap-y-1">
            <span className="tabular text-[14px] font-bold text-gold">{listing.priceDisplay}</span>
            <span className={`tabular text-[12.5px] font-semibold ${listing.paysIncome ? "text-cash" : "text-ink-3"}`}>
              {listing.incomePerDayDisplay}
            </span>
            {listing.paysIncome ? (
              <span className="tabular text-[11.5px] text-ink-3">{listing.incomePerHourDisplay}</span>
            ) : null}
            <span className="text-[11px] text-ink-3">
              {listing.districts.length > 0
                ? `Can buy in: ${listing.districts.map((district) => district.name).join(", ")}`
                : `Needs district type: ${listing.districtTypesLabel}`}
            </span>
          </div>
        </div>
        <div className="flex w-[196px] shrink-0 flex-col items-stretch justify-center gap-1">
          <button
            type="button"
            className={listing.available ? "btn btn-gold h-[32px] w-full text-[12px] font-bold" : "btn btn-secondary h-[32px] w-full text-[12px]"}
            disabled={!listing.available || busy}
            title={
              listing.available
                ? `Buy ${listing.name}${selectedDistrict ? ` in ${selectedDistrict.name}` : ""} through the ledger`
                : (listing.unavailableReason ?? "Not open to you yet")
            }
            onClick={onBuy}
          >
            {busy ? (
              <>
                <RefreshCw size={13} className="animate-spin" aria-hidden />
                Buying…
              </>
            ) : (
              listing.buyLabel
            )}
          </button>
          <div className="text-center text-[10.5px] leading-[14px] text-ink-3">
            {listing.available
              ? `${listing.paysIncome ? "Posts income daily" : "No income · one-time buy"} · ${
                  selectedDistrict ? `in ${selectedDistrict.name}` : "any district"
                }`
              : "Locked by requirements"}
          </div>
        </div>
      </div>

      <div className="mt-3 rounded-[5px] border border-line-subtle bg-inset/70 px-3 py-2">
        <div className="label-caps text-[9.5px] text-ink-3">Requirements</div>
        <ul className="mt-1 space-y-1">
          {listing.requirements.map((req) => (
            <RequirementLine key={req.key} met={req.met} label={req.label} />
          ))}
        </ul>
        {!listing.available && listing.unavailableReason ? (
          <p className="mt-1.5 text-[10.5px] leading-[14px] text-crimson-text">{listing.unavailableReason}</p>
        ) : null}
      </div>
    </section>
  );
}

function OwnedPropertyCard({
  property,
  busyKey,
  onCollect,
  onLease,
  onEndLease,
  onSell,
}: {
  property: PropertyManageView;
  busyKey: string | null;
  onCollect: () => void;
  onLease: () => void;
  onEndLease: () => void;
  onSell: () => void;
}) {
  const [confirmingSale, setConfirmingSale] = useState(false);
  const paysIncome = property.incomePerDayCents > 0;
  const busy = busyKey !== null;
  const collecting = busyKey === `collect-${property.id}`;
  const leasing = busyKey === `lease-${property.id}`;
  const endingLease = busyKey === `endlease-${property.id}`;
  return (
    <section className="panel shrink-0 p-3.5" aria-label={`Owned property: ${property.name}`}>
      <div className="flex items-start gap-3">
        <div className="flex h-[48px] w-[48px] shrink-0 items-center justify-center rounded-[5px] border border-line bg-inset">
          <Home size={20} strokeWidth={1.75} className="text-gold" aria-hidden />
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
            <h3 className="text-[15px] font-bold leading-[20px] text-ink">{property.name}</h3>
            <span className={property.leased ? "pill pill-gold" : "pill pill-active"}>{property.statusLabel}</span>
            <span className="pill pill-neutral">{property.ownerLabel}</span>
            {property.leased ? <span className="pill pill-gold">{property.leaseRentDisplay}</span> : null}
            {!paysIncome && !property.leased ? <span className="pill pill-neutral">No income</span> : null}
          </div>
          <div className="mt-1 flex flex-wrap items-baseline gap-x-3 gap-y-1">
            <span className={`tabular text-[14px] font-bold ${paysIncome || property.leased ? "text-gold" : "text-ink-3"}`}>
              {property.leased ? property.leaseRentDisplay : property.incomePerDayDisplay}
            </span>
            <span className="text-[11px] text-ink-3">
              {property.districtName} · bought for {property.purchaseDisplay}
            </span>
            <span className={`tabular text-[12px] font-semibold ${property.pendingCents > 0 ? "text-cash" : "text-ink-3"}`}>
              {property.pendingDisplay} waiting
            </span>
          </div>
          {property.leased ? (
            <p className="mt-1 text-[11px] leading-[15px] text-ink-2">{property.leaseDetail}</p>
          ) : null}
        </div>
        <div className="flex w-[196px] shrink-0 flex-col items-stretch justify-center gap-1">
          <button
            type="button"
            className={property.canCollect ? "btn btn-gold h-[32px] w-full text-[12px] font-bold" : "btn btn-secondary h-[32px] w-full text-[12px]"}
            disabled={!property.canCollect || busy}
            title={property.canCollect ? `Collect ${property.pendingDisplay} through the ledger` : "Nothing to collect from this property yet"}
            onClick={onCollect}
          >
            {collecting ? (
              <>
                <RefreshCw size={13} className="animate-spin" aria-hidden />
                Collecting…
              </>
            ) : (
              <>
                <Wallet size={14} strokeWidth={2} aria-hidden />
                {property.collectLabel}
              </>
            )}
          </button>
          <div className="truncate text-center text-[10.5px] text-ink-3">To {property.destinationLabel}</div>
        </div>
      </div>

      <div className="mt-3 flex flex-wrap items-center justify-between gap-2 rounded-[5px] border border-line-subtle bg-inset/70 px-3 py-2">
        <div className="min-w-0">
          <div className="label-caps text-[9.5px] text-ink-3">Lease or sell</div>
          <div className="tabular text-[11.5px] leading-[16px] text-ink-2">
            {property.leased
              ? `Leased · ${property.leaseRentDisplay} posts at each day boundary`
              : `Fair value ${property.saleValueDisplay} · lease pays ${property.leaseRentDisplay} for 7 days`}
          </div>
          {!property.leased && !property.canLease && property.leaseBlockedReason ? (
            <div className="mt-0.5 text-[10.5px] leading-[14px] text-crimson-text">{property.leaseBlockedReason}</div>
          ) : null}
          {property.sellBlockedReason ? (
            <div className="mt-0.5 text-[10.5px] leading-[14px] text-ink-3">{property.sellBlockedReason}</div>
          ) : null}
        </div>
        <div className="flex shrink-0 flex-wrap items-center gap-1.5">
          {property.leased ? (
            <button
              type="button"
              className="btn btn-secondary h-[30px] shrink-0 px-2.5 text-[11.5px]"
              disabled={busy}
              title="End the lease early; rent already posted stays in the holding account"
              onClick={onEndLease}
            >
              {endingLease ? (
                <>
                  <RefreshCw size={12} className="animate-spin" aria-hidden />
                  Ending…
                </>
              ) : (
                <>
                  <KeyRound size={13} strokeWidth={2} aria-hidden />
                  {property.endLeaseLabel}
                </>
              )}
            </button>
          ) : (
            <button
              type="button"
              className={property.canLease ? "btn btn-gold h-[30px] shrink-0 px-2.5 text-[11.5px] font-bold" : "btn btn-secondary h-[30px] shrink-0 px-2.5 text-[11.5px]"}
              disabled={!property.canLease || busy}
              title={property.canLease ? `${property.leaseLabel}: ${property.leaseRentDisplay} for 7 days` : (property.leaseBlockedReason ?? property.leaseLabel)}
              onClick={onLease}
            >
              {leasing ? (
                <>
                  <RefreshCw size={12} className="animate-spin" aria-hidden />
                  Leasing…
                </>
              ) : (
                <>
                  <KeyRound size={13} strokeWidth={2} aria-hidden />
                  {property.leaseLabel}
                </>
              )}
            </button>
          )}
          <button
            type="button"
            className={property.canSell ? "btn btn-gold h-[30px] shrink-0 px-2.5 text-[11.5px] font-bold" : "btn btn-secondary h-[30px] shrink-0 px-2.5 text-[11.5px]"}
            disabled={!property.canSell || busy}
            title={property.canSell ? `${property.sellLabel} for ${property.saleValueDisplay}` : (property.sellBlockedReason ?? property.sellLabel)}
            onClick={() => setConfirmingSale(true)}
          >
            <HandCoins size={13} strokeWidth={2} aria-hidden />
            {property.sellLabel}
          </button>
        </div>
      </div>

      {confirmingSale ? (
        <div
          className="mt-2 rounded-[5px] border border-gold-line bg-[rgba(210,165,72,0.10)] px-2.5 py-2"
          role="alertdialog"
          aria-label="Confirm property sale"
        >
          <div className="text-[11.5px] font-bold text-gold-bright">
            Sell {property.name} for {property.saleValueDisplay}?
          </div>
          <p className="mt-0.5 text-[10.5px] leading-[14px] text-ink-2">
            You receive {property.saleValueDisplay} from the city account through the ledger plus{" "}
            {property.pendingDisplay} waiting income in your wallet. The property is removed.
          </p>
          <div className="mt-1.5 flex gap-1.5">
            <button
              type="button"
              className="btn btn-gold h-[28px] px-2.5 text-[11px] font-bold"
              disabled={busy}
              onClick={() => {
                setConfirmingSale(false);
                onSell();
              }}
            >
              Confirm sell · {property.saleValueDisplay}
            </button>
            <button
              type="button"
              className="btn btn-secondary h-[28px] px-2.5 text-[11px]"
              disabled={busy}
              onClick={() => setConfirmingSale(false)}
            >
              Cancel
            </button>
          </div>
        </div>
      ) : null}
    </section>
  );
}

/** Properties screen: the property market, buying and owned properties. */
export function PropertiesPage() {
  const navigate = useNavigate();
  const [notice, setNotice] = useNotice();
  const [phase, setPhase] = useState<Phase>("loading");
  const [ready, setReady] = useState<ReadyScreen | null>(null);
  const [needsWorld, setNeedsWorld] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [purchaseNotice, setPurchaseNotice] = useState<BuyPropertyResult["notice"] | null>(null);
  const [collectNotice, setCollectNotice] = useState<CollectNotice | null>(null);
  const [actionNotice, setActionNotice] = useState<PropertyActionResult["notice"] | null>(null);
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    fetchProperties()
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

  const runPropertyAction = useCallback(
    (key: string, call: () => Promise<PropertyActionResult>) => {
      setBusyKey(key);
      setActionError(null);
      setCollectNotice(null);
      setPurchaseNotice(null);
      call()
        .then((result) => {
          if (result.screen.kind === "ready") {
            setReady(result.screen);
          }
          setActionNotice(result.notice);
        })
        .catch((cause: unknown) => {
          setActionError(cause instanceof Error ? cause.message : String(cause));
        })
        .finally(() => setBusyKey(null));
    },
    [],
  );

  const buy = useCallback((listing: PropertyListingView) => {
    const key = `buy-${listing.defId}`;
    const selected = listing.districts.find((district) => district.selected);
    setBusyKey(key);
    setActionError(null);
    setCollectNotice(null);
    setActionNotice(null);
    buyProperty({ propertyDefId: listing.defId, districtId: selected?.id ?? null })
      .then((result) => {
        if (result.screen.kind === "ready") {
          setReady(result.screen);
        }
        setPurchaseNotice(result.notice);
      })
      .catch((cause: unknown) => {
        setActionError(cause instanceof Error ? cause.message : String(cause));
      })
      .finally(() => setBusyKey(null));
  }, []);

  const collect = useCallback((property: PropertyManageView) => {
    setBusyKey(`collect-${property.id}`);
    setActionError(null);
    setPurchaseNotice(null);
    setActionNotice(null);
    collectIncome({ targetKind: "property", targetId: property.id })
      .then(async (result) => {
        setCollectNotice(result.notice);
        const fresh = await fetchProperties();
        if (fresh.kind === "ready") {
          setReady(fresh);
        }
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
          <span className="text-[13px] text-ink-2">Walking the property market…</span>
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
              <h1 className="text-[16px] font-bold text-ink">We could not open the property market</h1>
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

  const { dashboard, load, market, owned, summary, totalPendingDisplay, marketSummary } = ready;

  return (
    <div className="flex h-full min-w-0 flex-col overflow-hidden bg-void">
      <DashboardTopNav view={dashboard} activeTab="properties" onNotice={setNotice} />
      <ResourceStrip view={dashboard} onNotice={setNotice} />

      <div className="grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_292px] gap-[10px] overflow-hidden p-[10px] 2xl:grid-cols-[minmax(0,1fr)_320px]">
        <main className="flex min-h-0 min-w-0 flex-col gap-[10px] overflow-y-auto pr-0.5" aria-label="Properties">
          <section className="panel shrink-0 p-3.5" aria-label="Property overview">
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div className="min-w-0">
                <h1 className="flex items-center gap-2 text-[20px] font-bold leading-[26px] text-gold-bright">
                  <Building2 size={20} strokeWidth={2} className="text-crimson-bright" aria-hidden />
                  Properties
                </h1>
                <p className="mt-1 text-[12.5px] leading-[18px] text-ink-2">{summary}</p>
              </div>
              <span className="pill pill-neutral">Day {dashboard.world.day.toLocaleString("en-US")}</span>
            </div>
            <div className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-4">
              <StatTile label="Owned" value={String(owned.length)} hint="Properties you own" />
              <StatTile
                label="Waiting to collect"
                value={totalPendingDisplay}
                valueClass={owned.some((property) => property.canCollect) ? "text-cash" : "text-ink"}
                hint="Income posted at the last day boundary, held in ledger escrow accounts"
              />
              <StatTile label="Wallet" value={dashboard.resources.cashDisplay} valueClass="text-cash" hint="Purchases pay from the wallet through the ledger" />
              <StatTile label="Dashboard count" value={String(dashboard.counts.properties)} hint="The owned property count shown on the dashboard" />
            </div>
            <p className="mt-2 text-[11.5px] text-ink-3">{marketSummary}</p>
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

          {purchaseNotice ? (
            <section
              className="panel shrink-0 border-l-[3px] border-l-cash p-3.5"
              role="status"
              aria-label="Purchase result"
            >
              <div className="flex items-start gap-2.5">
                <CheckCircle2 size={19} strokeWidth={2} className="mt-0.5 shrink-0 text-cash" aria-hidden />
                <div className="min-w-0 flex-1">
                  <div className="text-[15px] font-bold leading-[20px] text-cash">{purchaseNotice.title}</div>
                  <p className="mt-0.5 text-[12.5px] leading-[18px] text-ink-2">{purchaseNotice.message}</p>
                  <div className="tabular mt-1.5 text-[11px] text-ink-3">
                    Ledger entry {purchaseNotice.ledgerTxId} · {purchaseNotice.ledgerMemo}
                  </div>
                </div>
                <button
                  type="button"
                  className="btn btn-secondary h-[28px] px-2.5 text-[11px]"
                  onClick={() => setPurchaseNotice(null)}
                >
                  Dismiss
                </button>
              </div>
            </section>
          ) : null}

          {actionNotice ? (
            <section
              className="panel shrink-0 border-l-[3px] border-l-cash p-3.5"
              role="status"
              aria-label="Property action result"
            >
              <div className="flex items-start gap-2.5">
                <CheckCircle2 size={19} strokeWidth={2} className="mt-0.5 shrink-0 text-cash" aria-hidden />
                <div className="min-w-0 flex-1">
                  <div className="text-[15px] font-bold leading-[20px] text-cash">{actionNotice.title}</div>
                  <p className="mt-0.5 text-[12.5px] leading-[18px] text-ink-2">{actionNotice.message}</p>
                  {actionNotice.ledgerTxId ? (
                    <div className="tabular mt-1.5 text-[11px] text-ink-3">
                      Ledger entry {actionNotice.ledgerTxId} · {actionNotice.ledgerMemo}
                    </div>
                  ) : null}
                </div>
                <button
                  type="button"
                  className="btn btn-secondary h-[28px] px-2.5 text-[11px]"
                  onClick={() => setActionNotice(null)}
                >
                  Dismiss
                </button>
              </div>
            </section>
          ) : null}

          {collectNotice ? (
            <section
              className="panel shrink-0 border-l-[3px] border-l-cash p-3.5"
              role="status"
              aria-label="Collection result"
            >
              <div className="flex items-start gap-2.5">
                <CheckCircle2 size={19} strokeWidth={2} className="mt-0.5 shrink-0 text-cash" aria-hidden />
                <div className="min-w-0 flex-1">
                  <div className="text-[15px] font-bold leading-[20px] text-cash">{collectNotice.title}</div>
                  <p className="mt-0.5 text-[12.5px] leading-[18px] text-ink-2">{collectNotice.message}</p>
                  <div className="tabular mt-1.5 text-[11px] text-ink-3">
                    Ledger entry {collectNotice.ledgerTxId} · {collectNotice.ledgerMemo}
                  </div>
                </div>
                <button
                  type="button"
                  className="btn btn-secondary h-[28px] px-2.5 text-[11px]"
                  onClick={() => setCollectNotice(null)}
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
              <Home size={16} strokeWidth={2} aria-hidden />
              Your Properties
            </h2>
            <span className="text-[11.5px] text-ink-3">{owned.length} owned · full daily income posts at the day boundary (00:00 UTC)</span>
          </div>
          {owned.length === 0 ? (
            <section
              className="rounded-[6px] border border-dashed border-line-strong bg-inset/50 px-4 py-5 text-center"
              aria-label="No properties"
            >
              <Home size={22} strokeWidth={1.5} className="mx-auto text-ink-3" aria-hidden />
              <p className="mt-1.5 text-[13px] font-semibold text-ink">You do not own a property yet.</p>
              <p className="mt-0.5 text-[11.5px] leading-[16px] text-ink-3">
                Buy a property from the market below. Income properties post daily income and collect
                through the ledger, the same way as businesses.
              </p>
            </section>
          ) : (
            owned.map((property) => (
              <OwnedPropertyCard
                key={property.id}
                property={property}
                busyKey={busyKey}
                onCollect={() => collect(property)}
                onLease={() =>
                  runPropertyAction(`lease-${property.id}`, () =>
                    leaseProperty({ propertyId: property.id }),
                  )
                }
                onEndLease={() =>
                  runPropertyAction(`endlease-${property.id}`, () =>
                    endPropertyLease({ propertyId: property.id }),
                  )
                }
                onSell={() =>
                  runPropertyAction(`sell-${property.id}`, () => sellProperty({ propertyId: property.id }))
                }
              />
            ))
          )}

          <div className="mt-1 flex items-center gap-2">
            <h2 className="flex items-center gap-1.5 text-[15px] font-bold text-gold">
              <Building2 size={16} strokeWidth={2} aria-hidden />
              Property Market
            </h2>
            <span className="text-[11.5px] text-ink-3">Real prices, income, districts and requirements from the content pack</span>
          </div>
          {market.map((listing) => (
            <ListingCard
              key={listing.defId}
              listing={listing}
              busy={busyKey === `buy-${listing.defId}`}
              onBuy={() => buy(listing)}
            />
          ))}
        </main>

        <aside className="flex min-h-0 flex-col gap-[8px] overflow-y-auto pr-0.5" aria-label="How property works">
          <section className="panel-gradient shrink-0 p-3" aria-label="How property works">
            <h2 className="mb-1.5 text-[15px] font-bold text-gold">How Property Works</h2>
            <ul className="space-y-1.5 text-[11.5px] leading-[16px] text-ink-2">
              <li>
                <span className="font-semibold text-ink">Buy.</span> The price leaves your wallet through the
                ledger as a balanced purchase posting. The property appears here, on Manage Business and in
                the dashboard property count.
              </li>
              <li>
                <span className="font-semibold text-ink">Daily income.</span> At every day boundary (00:00
                UTC) the tick pipeline posts each income property&rsquo;s daily income into its holding
                account.
              </li>
              <li>
                <span className="font-semibold text-ink">Collect.</span> Collect moves the waiting balance to
                your wallet through the ledger. Manage Business does the same.
              </li>
              <li>
                <span className="font-semibold text-ink">Lease.</span> A lease runs 7 days. At each day
                boundary the tick pipeline posts rent to the property holding account instead of the normal
                income. Rent is the larger of daily income or 1% of the purchase price. End the lease early at
                any time; rent already posted stays waiting to collect.
              </li>
              <li>
                <span className="font-semibold text-ink">Sell.</span> Sell pays 75% of the purchase price from
                the city account through the ledger, and sweeps waiting income to your wallet. A leased
                property must end its lease before it can be sold.
              </li>
              <li>
                <span className="font-semibold text-ink">Requirements.</span> A property needs the right
                rank, a district of an allowed type in your city, and enough cash in the wallet.
              </li>
            </ul>
          </section>

          <section className="panel-gradient shrink-0 p-3" aria-label="Ledger note">
            <h2 className="mb-1.5 text-[15px] font-bold text-gold">Ledger Trail</h2>
            <div className="rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2 text-[11px] leading-[15px] text-ink-2">
              <div className="font-semibold text-ink">Purchase</div>
              Wallet → city account
              <div className="mt-1.5 font-semibold text-ink">Daily income</div>
              Income source → property holding account
              <div className="mt-1.5 font-semibold text-ink">Collect</div>
              Holding account → your wallet
              <div className="mt-1.5 font-semibold text-ink">Lease rent</div>
              Income source → property holding account
              <div className="mt-1.5 font-semibold text-ink">Sale</div>
              City account → your wallet
            </div>
          </section>

          <button
            type="button"
            className="btn btn-secondary h-[32px] w-full shrink-0 text-[12px]"
            onClick={() => navigate("/businesses")}
          >
            <Briefcase size={14} strokeWidth={2} aria-hidden />
            Open Manage Business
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
