import {
  ArrowLeft,
  Briefcase,
  Building2,
  CheckCircle2,
  CircleAlert,
  HandCoins,
  Home,
  RefreshCw,
  TrendingUp,
  UserPlus,
  Wallet,
  XCircle,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Navigate, useNavigate } from "react-router-dom";

import {
  businesses as fetchBusinesses,
  buyBusiness,
  closeBusiness,
  collectIncome,
  sellBusiness,
  staffBusiness,
  upgradeBusiness,
  type BusinessActionResult,
  type BusinessListingView,
  type BusinessManageView,
  type BusinessesScreen,
  type CollectNotice,
  type PropertyManageView,
} from "../../lib/ipc";
import { DashboardTopNav } from "./DashboardTopNav";
import { ResourceStrip } from "./ResourceStrip";
import { useNotice } from "./useNotice";

type Phase = "loading" | "ready" | "error";

const INDUSTRY_ORDER = [
  "Hospitality",
  "Nightlife",
  "Gambling",
  "Logistics",
  "Construction",
  "Retail",
  "Protection",
  "Contraband",
];

type ReadyScreen = Extract<BusinessesScreen, { kind: "ready" }>;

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

function CollectButton({
  label,
  canCollect,
  busy,
  title,
  onClick,
}: {
  label: string;
  canCollect: boolean;
  busy: boolean;
  title: string;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      className={canCollect ? "btn btn-gold h-[32px] w-full text-[12px] font-bold" : "btn btn-secondary h-[32px] w-full text-[12px]"}
      disabled={!canCollect || busy}
      title={title}
      onClick={onClick}
    >
      {busy ? (
        <>
          <RefreshCw size={13} className="animate-spin" aria-hidden />
          Collecting…
        </>
      ) : (
        <>
          <Wallet size={14} strokeWidth={2} aria-hidden />
          {label}
        </>
      )}
    </button>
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

function BusinessCard({
  business,
  busyKey,
  onCollect,
  onHireRole,
  onUpgrade,
  onSell,
  onClose,
}: {
  business: BusinessManageView;
  busyKey: string | null;
  onCollect: () => void;
  onHireRole: (roleId: string) => void;
  onUpgrade: () => void;
  onSell: () => void;
  onClose: () => void;
}) {
  const [confirming, setConfirming] = useState<"sell" | "close" | null>(null);
  const collecting = busyKey === `collect-${business.id}`;
  const upgrading = busyKey === `upgrade-${business.id}`;
  const busy = busyKey !== null;
  return (
    <section className="panel shrink-0 p-3.5" aria-label={`Business: ${business.name}`}>
      <div className="flex items-start gap-3">
        <img
          src={`/assets/business-${business.thumbnailId}.jpg`}
          alt=""
          className="h-[78px] w-[104px] shrink-0 rounded-[5px] border border-line object-cover"
        />
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
            <h3 className="text-[15px] font-bold leading-[20px] text-ink">{business.name}</h3>
            <span className={business.statusLabel === "Active" ? "pill pill-active" : "pill pill-gold"}>
              {business.statusLabel}
            </span>
            <span className="pill pill-neutral">{business.ownerLabel}</span>
            <span className="pill pill-gold">Tier {business.tier}</span>
            <span className="pill pill-neutral">{business.staffDisplay}</span>
          </div>
          <p className="mt-0.5 line-clamp-2 text-[12px] leading-[17px] text-ink-2">{business.description}</p>
          <div className="mt-1.5 flex flex-wrap items-baseline gap-x-3 gap-y-1">
            <span className="tabular text-[14px] font-bold text-gold">{business.incomePerDayDisplay}</span>
            <span className="tabular text-[12px] font-semibold text-cash">{business.incomePerHourDisplay}</span>
            <span className="text-[11px] text-ink-3">
              {business.districtName} · bought for {business.purchaseDisplay}
            </span>
          </div>
          <p className="mt-1 text-[11px] leading-[15px] text-ink-3">{business.statusDetail}</p>
        </div>
      </div>

      <div className="mt-3 flex items-stretch gap-3">
        <div className="min-w-0 flex-1 rounded-[5px] border border-line-subtle bg-inset/70 px-3 py-2">
          <div className="flex items-baseline justify-between gap-2">
            <span className="label-caps text-[9.5px] text-ink-3">Waiting to collect</span>
            <span
              className={`tabular text-[15px] font-bold ${
                business.pendingCents > 0 ? "text-cash" : "text-ink-3"
              }`}
            >
              {business.pendingDisplay}
            </span>
          </div>
          <div className="mt-1 text-[10.5px] leading-[14px] text-ink-3">
            {business.nextIncomeDisplay} · Collect moves it to your {business.destinationLabel.toLowerCase()}.
          </div>
        </div>
        <div className="flex w-[196px] shrink-0 flex-col justify-center gap-1">
          <CollectButton
            label={business.collectLabel}
            canCollect={business.canCollect}
            busy={collecting}
            title={
              business.canCollect
                ? `Collect ${business.pendingDisplay} through the ledger into your ${business.destinationLabel.toLowerCase()}`
                : "Daily income posts at the next day boundary (00:00 UTC)"
            }
            onClick={onCollect}
          />
          <div className="truncate text-center text-[10.5px] text-ink-3" title={`Destination: ${business.destinationLabel}`}>
            To {business.destinationLabel}
          </div>
        </div>
      </div>

      <div className="mt-2.5 rounded-[5px] border border-line-subtle bg-inset/70 px-3 py-2">
        <div className="flex items-baseline justify-between gap-2">
          <div className="label-caps text-[9.5px] text-ink-3">Staff roles</div>
          <div className="tabular text-[11px] text-ink-2">
            {business.staffDisplay} · {business.payrollDisplay}
          </div>
        </div>
        <div className="mt-1.5 space-y-1.5">
          {business.roles.map((role) => {
            const hiring = busyKey === `role-${business.id}-${role.roleId}`;
            return (
              <div
                key={role.roleId}
                className="flex items-center justify-between gap-2 rounded-[5px] border border-line-subtle bg-panel/60 px-2.5 py-1.5"
              >
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
                    <span className="text-[12px] font-bold text-ink">{role.name}</span>
                    <span className="tabular text-[11px] font-semibold text-gold">{role.wageDisplay}</span>
                    <span className="pill pill-neutral">
                      {role.staff} of {role.maxStaff}
                    </span>
                    <span className="text-[10.5px] text-ink-3">{role.effectDisplay}</span>
                  </div>
                  <div className="mt-0.5 text-[10.5px] leading-[14px] text-ink-3">{role.description}</div>
                  {role.canHire ? (
                    <div className="mt-0.5 text-[10.5px] leading-[14px] text-ink-3">{role.signingFeeDisplay}</div>
                  ) : role.blockedReason ? (
                    <div className="mt-0.5 text-[10.5px] leading-[14px] text-crimson-text">{role.blockedReason}</div>
                  ) : null}
                </div>
                <button
                  type="button"
                  className={
                    role.canHire
                      ? "btn btn-gold h-[30px] shrink-0 px-3 text-[11.5px] font-bold"
                      : "btn btn-secondary h-[30px] shrink-0 px-3 text-[11.5px]"
                  }
                  disabled={!role.canHire || busy}
                  title={
                    role.canHire
                      ? `${role.hireLabel} for ${role.signingFeeDisplay} (${role.wageDisplay})`
                      : (role.blockedReason ?? role.hireLabel)
                  }
                  onClick={() => onHireRole(role.roleId)}
                >
                  {hiring ? (
                    <>
                      <RefreshCw size={12} className="animate-spin" aria-hidden />
                      Hiring…
                    </>
                  ) : (
                    <>
                      <UserPlus size={13} strokeWidth={2} aria-hidden />
                      {role.hireLabel}
                    </>
                  )}
                </button>
              </div>
            );
          })}
        </div>
        <div className="mt-1.5 text-[10.5px] leading-[14px] text-ink-3">
          Payroll leaves your {business.destinationLabel.toLowerCase()} at the day boundary. A role that cannot be
          paid leaves the business.
        </div>
      </div>

      <div className="mt-2.5 grid grid-cols-1 gap-2 sm:grid-cols-2">
        <div className="rounded-[5px] border border-line-subtle bg-inset/70 px-3 py-2">
          <div className="flex items-center justify-between gap-2">
            <div className="min-w-0">
              <div className="label-caps text-[9.5px] text-ink-3">Upgrades</div>
              <div className="text-[11.5px] leading-[16px] text-ink-2">{business.tierMultiplierDisplay}</div>
            </div>
            <button
              type="button"
              className={business.canUpgrade ? "btn btn-gold h-[30px] shrink-0 px-3 text-[11.5px] font-bold" : "btn btn-secondary h-[30px] shrink-0 px-3 text-[11.5px]"}
              disabled={!business.canUpgrade || busy}
              title={business.canUpgrade ? `${business.upgradeLabel}${business.upgradeCostDisplay ? ` for ${business.upgradeCostDisplay}` : ""}` : (business.upgradeBlockedReason ?? business.upgradeLabel)}
              onClick={onUpgrade}
            >
              {upgrading ? (
                <>
                  <RefreshCw size={12} className="animate-spin" aria-hidden />
                  Upgrading…
                </>
              ) : (
                <>
                  <TrendingUp size={13} strokeWidth={2} aria-hidden />
                  {business.upgradeLabel}
                </>
              )}
            </button>
          </div>
          <div className="mt-1 text-[10.5px] leading-[14px] text-ink-3">
            {business.canUpgrade
              ? `${business.upgradeCostDisplay ?? ""} paid from your ${business.destinationLabel.toLowerCase() === "wallet" ? "wallet" : "crew treasury"}`
              : (business.upgradeBlockedReason ?? business.upgradeLabel)}
          </div>
        </div>

        <div className="rounded-[5px] border border-line-subtle bg-inset/70 px-3 py-2">
          <div className="min-w-0">
            <div className="label-caps text-[9.5px] text-ink-3">Sell or close</div>
            <div className="tabular text-[11.5px] leading-[16px] text-ink-2">
              Fair value {business.saleValueDisplay}
            </div>
          </div>
          <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
            <button
              type="button"
              className={(business.canSell ? "btn btn-gold h-[30px] flex-1 justify-center px-2.5 text-[11.5px] font-bold" : "btn btn-secondary h-[30px] flex-1 justify-center px-2.5 text-[11.5px]")}
              disabled={!business.canSell || busy}
              title={business.canSell ? `${business.sellLabel} for ${business.saleValueDisplay}` : (business.sellBlockedReason ?? business.sellLabel)}
              onClick={() => setConfirming("sell")}
            >
              <HandCoins size={13} strokeWidth={2} aria-hidden />
              {business.sellLabel}
            </button>
            <button
              type="button"
              className={(business.canClose ? "btn btn-secondary h-[30px] flex-1 justify-center px-2.5 text-[11.5px] text-crimson-text" : "btn btn-secondary h-[30px] flex-1 justify-center px-2.5 text-[11.5px]")}
              disabled={!business.canClose || busy}
              title={business.canClose ? business.closeLabel : (business.closeBlockedReason ?? business.closeLabel)}
              onClick={() => setConfirming("close")}
            >
              <XCircle size={13} strokeWidth={2} aria-hidden />
              {business.closeLabel}
            </button>
          </div>
          <div className="mt-1 text-[10.5px] leading-[14px] text-ink-3">
            {business.canSell
              ? "Sell pays fair value from the city account through the ledger and sweeps waiting income to you."
              : (business.sellBlockedReason ?? business.sellLabel)}
          </div>
          {confirming ? (
            <div
              className="mt-2 rounded-[5px] border border-gold-line bg-[rgba(210,165,72,0.10)] px-2.5 py-2"
              role="alertdialog"
              aria-label={confirming === "sell" ? "Confirm sale" : "Confirm close"}
            >
              <div className="text-[11.5px] font-bold text-gold-bright">
                {confirming === "sell"
                  ? `Sell ${business.name} for ${business.saleValueDisplay}?`
                  : `Close ${business.name} permanently?`}
              </div>
              <p className="mt-0.5 text-[10.5px] leading-[14px] text-ink-2">
                {confirming === "sell"
                  ? `You receive ${business.saleValueDisplay} plus ${business.pendingDisplay} waiting income in your ${business.destinationLabel.toLowerCase()}. The business is removed.`
                  : `The business is removed and waiting income (${business.pendingDisplay}) is paid out first. There is no sale payout.`}
              </p>
              <div className="mt-1.5 flex gap-1.5">
                <button
                  type="button"
                  className={confirming === "sell" ? "btn btn-gold h-[28px] px-2.5 text-[11px] font-bold" : "btn btn-secondary h-[28px] px-2.5 text-[11px] text-crimson-text"}
                  disabled={busy}
                  onClick={() => {
                    const action = confirming;
                    setConfirming(null);
                    if (action === "sell") {
                      onSell();
                    } else {
                      onClose();
                    }
                  }}
                >
                  {confirming === "sell" ? `Confirm sell · ${business.saleValueDisplay}` : "Confirm close · no payout"}
                </button>
                <button
                  type="button"
                  className="btn btn-secondary h-[28px] px-2.5 text-[11px]"
                  disabled={busy}
                  onClick={() => setConfirming(null)}
                >
                  Cancel
                </button>
              </div>
            </div>
          ) : null}
        </div>
      </div>
    </section>
  );
}

function BusinessListingCard({
  listing,
  busy,
  onBuy,
}: {
  listing: BusinessListingView;
  busy: boolean;
  onBuy: () => void;
}) {
  const selectedDistrict = listing.districts.find((district) => district.selected);
  return (
    <section className="panel shrink-0 p-3.5" aria-label={`Business listing: ${listing.name}`}>
      <div className="flex items-start gap-3">
        <div className="flex h-[54px] w-[54px] shrink-0 items-center justify-center rounded-[5px] border border-line bg-inset">
          <Briefcase size={22} strokeWidth={1.75} className={listing.available ? "text-gold" : "text-ink-3"} aria-hidden />
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
            <h3 className="text-[15px] font-bold leading-[20px] text-ink">{listing.name}</h3>
            <span className="pill pill-gold">{listing.industryLabel}</span>
            {listing.ownedCount > 0 ? (
              <span className="pill pill-active">Owned ×{listing.ownedCount}</span>
            ) : null}
            <span className="pill pill-neutral">{listing.districtTypesLabel}</span>
          </div>
          <p className="mt-0.5 text-[12px] leading-[17px] text-ink-2">{listing.description}</p>
          <div className="mt-1.5 flex flex-wrap items-baseline gap-x-3 gap-y-1">
            <span className="tabular text-[14px] font-bold text-gold">{listing.priceDisplay}</span>
            <span className={`tabular text-[12.5px] font-semibold ${listing.incomePerDayCents > 0 ? "text-cash" : "text-ink-3"}`}>
              {listing.incomePerDayDisplay}
            </span>
            <span className="text-[11px] text-ink-3">
              {listing.staffNote} ·{" "}
              {selectedDistrict ? `in ${selectedDistrict.name}` : "no valid district in this city"}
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
              ? `Opens with 0 staff · ${selectedDistrict ? `in ${selectedDistrict.name}` : "any district"}`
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

function PropertyCard({
  property,
  busy,
  onCollect,
}: {
  property: PropertyManageView;
  busy: boolean;
  onCollect: () => void;
}) {
  const paysIncome = property.incomePerDayCents > 0;
  return (
    <section className="panel shrink-0 p-3.5" aria-label={`Property: ${property.name}`}>
      <div className="flex items-start gap-3">
        <div className="flex h-[54px] w-[54px] shrink-0 items-center justify-center rounded-[5px] border border-line bg-inset">
          <Home size={22} strokeWidth={1.75} className="text-gold" aria-hidden />
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
            <h3 className="text-[15px] font-bold leading-[20px] text-ink">{property.name}</h3>
            <span className={property.leased ? "pill pill-gold" : "pill pill-active"}>{property.statusLabel}</span>
            <span className="pill pill-neutral">{property.ownerLabel}</span>
            {!paysIncome && !property.leased ? <span className="pill pill-neutral">No income</span> : null}
          </div>
          <p className="mt-0.5 line-clamp-2 text-[12px] leading-[17px] text-ink-2">{property.description}</p>
          <div className="mt-1.5 flex flex-wrap items-baseline gap-x-3 gap-y-1">
            <span className={`tabular text-[14px] font-bold ${paysIncome || property.leased ? "text-gold" : "text-ink-3"}`}>
              {property.leased ? property.leaseRentDisplay : property.incomePerDayDisplay}
            </span>
            {property.leased ? <span className="pill pill-gold">Leased</span> : null}
            <span className="text-[11px] text-ink-3">
              {property.districtName} · bought for {property.purchaseDisplay}
            </span>
          </div>
        </div>
      </div>
      <div className="mt-3 flex items-stretch gap-3">
        <div className="min-w-0 flex-1 rounded-[5px] border border-line-subtle bg-inset/70 px-3 py-2">
          <div className="flex items-baseline justify-between gap-2">
            <span className="label-caps text-[9.5px] text-ink-3">Waiting to collect</span>
            <span className={`tabular text-[15px] font-bold ${property.pendingCents > 0 ? "text-cash" : "text-ink-3"}`}>
              {property.pendingDisplay}
            </span>
          </div>
          <div className="mt-1 text-[10.5px] leading-[14px] text-ink-3">
            {property.leased
              ? `${property.leaseDetail} Collect moves rent to your ${property.destinationLabel.toLowerCase()}.`
              : paysIncome
                ? `Pays ${property.incomePerDayDisplay} at each day boundary. Collect moves it to your ${property.destinationLabel.toLowerCase()}.`
                : "This property does not pay income. It still counts as an owned asset."}
          </div>
        </div>
        <div className="flex w-[196px] shrink-0 flex-col justify-center gap-1">
          <CollectButton
            label={property.collectLabel}
            canCollect={property.canCollect}
            busy={busy}
            title={
              property.canCollect
                ? `Collect ${property.pendingDisplay} through the ledger`
                : "Nothing to collect from this property"
            }
            onClick={onCollect}
          />
          <div className="truncate text-center text-[10.5px] text-ink-3">To {property.destinationLabel}</div>
        </div>
      </div>
    </section>
  );
}

/** Manage Business screen: owned businesses and properties, real income, Collect. */
export function BusinessesPage() {
  const navigate = useNavigate();
  const [notice, setNotice] = useNotice();
  const [phase, setPhase] = useState<Phase>("loading");
  const [ready, setReady] = useState<ReadyScreen | null>(null);
  const [needsWorld, setNeedsWorld] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [collectNotice, setCollectNotice] = useState<CollectNotice | null>(null);
  const [actionNotice, setActionNotice] = useState<BusinessActionResult["notice"] | null>(null);
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [industryFilter, setIndustryFilter] = useState<string>("All");

  useEffect(() => {
    let cancelled = false;
    fetchBusinesses()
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

  const collect = useCallback((targetKind: "business" | "property", targetId: string) => {
    setBusyKey(`collect-${targetId}`);
    setActionError(null);
    setActionNotice(null);
    collectIncome({ targetKind, targetId })
      .then((result) => {
        if (result.screen.kind === "ready") {
          setReady(result.screen);
        }
        setCollectNotice(result.notice);
      })
      .catch((cause: unknown) => {
        setActionError(cause instanceof Error ? cause.message : String(cause));
      })
      .finally(() => setBusyKey(null));
  }, []);

  const runBusinessAction = useCallback(
    (key: string, call: () => Promise<BusinessActionResult>) => {
      setBusyKey(key);
      setActionError(null);
      setCollectNotice(null);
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

  const buy = useCallback(
    (listing: BusinessListingView) => {
      const selected = listing.districts.find((district) => district.selected);
      runBusinessAction(`buy-${listing.defId}`, () =>
        buyBusiness({ businessDefId: listing.defId, districtId: selected?.id ?? null }),
      );
    },
    [runBusinessAction],
  );

  const hireRole = useCallback(
    (business: BusinessManageView, roleId: string) => {
      runBusinessAction(`role-${business.id}-${roleId}`, () =>
        staffBusiness({ businessId: business.id, roleId }),
      );
    },
    [runBusinessAction],
  );

  const sell = useCallback(
    (business: BusinessManageView) => {
      runBusinessAction(`sell-${business.id}`, () => sellBusiness({ businessId: business.id }));
    },
    [runBusinessAction],
  );

  const close = useCallback(
    (business: BusinessManageView) => {
      runBusinessAction(`close-${business.id}`, () => closeBusiness({ businessId: business.id }));
    },
    [runBusinessAction],
  );

  const upgrade = useCallback(
    (business: BusinessManageView) => {
      runBusinessAction(`upgrade-${business.id}`, () => upgradeBusiness({ businessId: business.id }));
    },
    [runBusinessAction],
  );

  if (needsWorld) {
    return <Navigate to="/" replace />;
  }

  if (phase === "loading") {
    return (
      <div className="flex h-full items-center justify-center bg-void" role="status" aria-live="polite">
        <div className="flex flex-col items-center gap-2.5">
          <RefreshCw size={22} className="animate-spin text-gold" aria-hidden />
          <span className="text-[13px] text-ink-2">Counting the books…</span>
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
              <h1 className="text-[16px] font-bold text-ink">We could not open your businesses</h1>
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

  const { dashboard, load, businesses, properties, market, summary, totalPendingDisplay, marketSummary } = ready;
  const pendingCount =
    businesses.filter((b) => b.canCollect).length + properties.filter((p) => p.canCollect).length;
  const industryLabels = [
    ...INDUSTRY_ORDER.filter((label) => market.some((listing) => listing.industryLabel === label)),
    ...Array.from(
      new Set(
        market
          .map((listing) => listing.industryLabel)
          .filter((label) => !INDUSTRY_ORDER.includes(label)),
      ),
    ),
  ];
  const industryCounts = industryLabels.map((label) => ({
    label,
    count: market.filter((listing) => listing.industryLabel === label).length,
  }));
  const visibleMarket =
    industryFilter === "All" ? market : market.filter((listing) => listing.industryLabel === industryFilter);
  const marketGroups = industryLabels
    .map((label) => ({
      label,
      listings: visibleMarket.filter((listing) => listing.industryLabel === label),
    }))
    .filter((group) => group.listings.length > 0);

  return (
    <div className="flex h-full min-w-0 flex-col overflow-hidden bg-void">
      <DashboardTopNav view={dashboard} activeTab="businesses" onNotice={setNotice} />
      <ResourceStrip view={dashboard} onNotice={setNotice} />

      <div className="grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_292px] gap-[10px] overflow-hidden p-[10px] 2xl:grid-cols-[minmax(0,1fr)_320px]">
        <main className="flex min-h-0 min-w-0 flex-col gap-[10px] overflow-y-auto pr-0.5" aria-label="Manage Business">
          <section className="panel shrink-0 p-3.5" aria-label="Business overview">
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div className="min-w-0">
                <h1 className="flex items-center gap-2 text-[20px] font-bold leading-[26px] text-gold-bright">
                  <Briefcase size={20} strokeWidth={2} className="text-crimson-bright" aria-hidden />
                  Manage Business
                </h1>
                <p className="mt-1 text-[12.5px] leading-[18px] text-ink-2">{summary}</p>
              </div>
              <span className="pill pill-neutral">Day {dashboard.world.day.toLocaleString("en-US")}</span>
            </div>
            <div className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-4">
              <StatTile
                label="Waiting to collect"
                value={totalPendingDisplay}
                valueClass={pendingCount > 0 ? "text-cash" : "text-ink"}
                hint="Income posted at the last day boundary, held in ledger escrow accounts"
              />
              <StatTile label="Businesses" value={String(businesses.length)} hint="Personal and crew-owned" />
              <StatTile label="Properties" value={String(properties.length)} hint="Owned by you or your crew" />
              <StatTile
                label="Wallet"
                value={dashboard.resources.cashDisplay}
                valueClass="text-cash"
                hint={`${dashboard.resources.cashPerHourDisplay} projected from daily income`}
              />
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

          {actionNotice ? (
            <section
              className="panel shrink-0 border-l-[3px] border-l-cash p-3.5"
              role="status"
              aria-label="Business action result"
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
              <Building2 size={16} strokeWidth={2} aria-hidden />
              Businesses
            </h2>
            <span className="text-[11.5px] text-ink-3">
              {businesses.length} owned · full daily income posts at the day boundary (00:00 UTC)
            </span>
          </div>
          {businesses.length === 0 ? (
            <section className="panel shrink-0 p-4">
              <p className="text-[12.5px] text-ink-2">You do not own a business yet.</p>
            </section>
          ) : (
            businesses.map((business) => (
              <BusinessCard
                key={business.id}
                business={business}
                busyKey={busyKey}
                onCollect={() => collect("business", business.id)}
                onHireRole={(roleId) => hireRole(business, roleId)}
                onUpgrade={() => upgrade(business)}
                onSell={() => sell(business)}
                onClose={() => close(business)}
              />
            ))
          )}

          <div className="mt-1 flex items-center gap-2">
            <h2 className="flex items-center gap-1.5 text-[15px] font-bold text-gold">
              <Home size={16} strokeWidth={2} aria-hidden />
              Properties
            </h2>
            <span className="text-[11.5px] text-ink-3">{properties.length} owned</span>
          </div>
          {properties.length === 0 ? (
            <section className="rounded-[6px] border border-dashed border-line-strong bg-inset/50 px-4 py-5 text-center" aria-label="No properties">
              <Home size={22} strokeWidth={1.5} className="mx-auto text-ink-3" aria-hidden />
              <p className="mt-1.5 text-[13px] font-semibold text-ink">You do not own a property yet.</p>
              <p className="mt-0.5 text-[11.5px] leading-[16px] text-ink-3">
                Properties you own or your crew owns will appear here. Income properties post daily income and
                collect through the ledger the same way as businesses.
              </p>
            </section>
          ) : (
            properties.map((property) => (
              <PropertyCard
                key={property.id}
                property={property}
                busy={busyKey === `collect-${property.id}`}
                onCollect={() => collect("property", property.id)}
              />
            ))
          )}

          <div className="mt-1 flex flex-wrap items-center gap-x-2 gap-y-1">
            <h2 className="flex items-center gap-1.5 text-[15px] font-bold text-gold">
              <Briefcase size={16} strokeWidth={2} aria-hidden />
              Business Market
            </h2>
            <span className="text-[11.5px] text-ink-3">
              {visibleMarket.length} of {market.length} listings · grouped by industry
            </span>
          </div>
          <div className="flex flex-wrap items-center gap-1.5" role="group" aria-label="Filter business market by industry">
            <button
              type="button"
              aria-pressed={industryFilter === "All"}
              className={
                industryFilter === "All"
                  ? "btn btn-gold h-[28px] px-2.5 text-[11.5px] font-bold"
                  : "btn btn-secondary h-[28px] px-2.5 text-[11.5px]"
              }
              onClick={() => setIndustryFilter("All")}
            >
              All · {market.length}
            </button>
            {industryCounts.map(({ label, count }) => (
              <button
                key={label}
                type="button"
                aria-pressed={industryFilter === label}
                className={
                  industryFilter === label
                    ? "btn btn-gold h-[28px] px-2.5 text-[11.5px] font-bold"
                    : "btn btn-secondary h-[28px] px-2.5 text-[11.5px]"
                }
                onClick={() => setIndustryFilter(label)}
              >
                {label} · {count}
              </button>
            ))}
          </div>
          {marketGroups.map((group) => (
            <div key={group.label} className="flex min-w-0 flex-col gap-[10px]">
              <div className="flex items-center gap-2">
                <h3 className="text-[13px] font-bold uppercase tracking-[0.08em] text-gold">{group.label}</h3>
                <span className="text-[11px] text-ink-3">
                  {group.listings.length} {group.listings.length === 1 ? "business" : "businesses"}
                </span>
              </div>
              {group.listings.map((listing) => (
                <BusinessListingCard
                  key={listing.defId}
                  listing={listing}
                  busy={busyKey === `buy-${listing.defId}`}
                  onBuy={() => buy(listing)}
                />
              ))}
            </div>
          ))}
        </main>

        <aside className="flex min-h-0 flex-col gap-[8px] overflow-y-auto pr-0.5" aria-label="How income works">
          <section className="panel-gradient shrink-0 p-3" aria-label="How income works">
            <h2 className="mb-1.5 text-[15px] font-bold text-gold">How Income Works</h2>
            <ul className="space-y-1.5 text-[11.5px] leading-[16px] text-ink-2">
              <li>
                <span className="font-semibold text-ink">Daily posting.</span> At every day boundary (00:00
                UTC) the tick pipeline posts each business&rsquo;s income through the ledger into a holding
                account, then takes role payroll from your wallet or crew treasury. Nothing is added to your
                wallet until you collect it.
              </li>
              <li>
                <span className="font-semibold text-ink">Collect.</span> The Collect button moves the full
                waiting balance to your wallet (personal) or your crew treasury (crew-owned) as one
                balanced ledger transaction.
              </li>
              <li>
                <span className="font-semibold text-ink">Offline time.</span> When the app was closed, the
                tick pipeline catches up tick by tick. The offline cap is 8 hours, so at most 8 daily
                postings can accrue per absence.
              </li>
              <li>
                <span className="font-semibold text-ink">Roles and tiers.</span> A new business opens with 0
                staff. Each role has its own cap, signing fee, daily wage and effect. The business max staff
                caps all hiring. A role that cannot be paid leaves the business. Upgrades raise output: x1.00,
                x1.25, x1.55, x1.90, x2.30 and raise the sale value.
              </li>
              <li>
                <span className="font-semibold text-ink">Sell or close.</span> Sell pays 75% of the purchase
                price times the tier multiplier from the city account through the ledger, and sweeps waiting
                income to you. Close removes the business with no sale payout and sweeps waiting income first.
              </li>
              <li>
                <span className="font-semibold text-ink">Status.</span> Understaffed businesses post their
                scaled income. A business with 0 staff, or with net at or below zero, posts nothing.
              </li>
            </ul>
          </section>

          <section className="panel-gradient shrink-0 p-3" aria-label="Ledger note">
            <h2 className="mb-1.5 text-[15px] font-bold text-gold">Ledger Trail</h2>
            <p className="text-[11.5px] leading-[16px] text-ink-2">
              Each daily posting is recorded in the ledger as a business income entry for that tick, and
              each collection is recorded as a collect entry. Every posting balances against the income
              source or the holding account, so the ledger total stays at zero.
            </p>
            <div className="mt-2 rounded-[5px] border border-line-subtle bg-inset/70 px-2.5 py-2 text-[11px] leading-[15px] text-ink-2">
              <div className="font-semibold text-ink">Personal business</div>
              Daily income → holding account → your wallet
              <div className="mt-1.5 font-semibold text-ink">Crew business</div>
              Daily income → holding account → crew treasury
              <div className="mt-1.5 font-semibold text-ink">Buy · upgrades</div>
              Wallet or crew treasury → city account (buy) or sink (upgrades)
              <div className="mt-1.5 font-semibold text-ink">Roles · sell · close</div>
              Signing fees → sink; payroll → sink; sale value ← city account; pending income → owner
            </div>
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
