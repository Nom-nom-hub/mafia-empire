import { fireEvent, render, screen, within } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";

import * as ipc from "../../lib/ipc";
import type { BuyPropertyResult, PropertiesScreen } from "../../lib/ipc";
import { PropertiesPage } from "./PropertiesPage";
import { propertiesReadyScreen } from "./testFixtures";

vi.mock("../../lib/ipc", () => ({
  properties: vi.fn(),
  buyProperty: vi.fn(),
  collectIncome: vi.fn(),
  leaseProperty: vi.fn(),
  endPropertyLease: vi.fn(),
  sellProperty: vi.fn(),
}));

const mocked = vi.mocked(ipc);

function renderPage() {
  return render(
    <MemoryRouter initialEntries={["/properties"]}>
      <PropertiesPage />
    </MemoryRouter>,
  );
}

function withOwned(): Extract<PropertiesScreen, { kind: "ready" }> {
  const base = propertiesReadyScreen();
  const owned = {
    id: "prop-1",
    defId: "lantern_rentals",
    name: "Lantern Rentals",
    description: "Two floors of rented rooms above a noisy bar.",
    districtName: "Lantern Quarter",
    ownerLabel: "Personal",
    statusLabel: "Owned",
    incomePerDayCents: 18_000,
    incomePerDayDisplay: "$180.00/day",
    pendingCents: 0,
    pendingDisplay: "$0.00",
    canCollect: false,
    collectLabel: "Nothing to collect yet",
    destinationLabel: "Wallet",
    purchaseDisplay: "$12,000.00",
    leased: false,
    leaseRentCentsPerDay: 12_000,
    leaseRentDisplay: "$120.00/day",
    leaseDetail: "Not leased. A lease runs 7 days.",
    saleValueCents: 900_000,
    saleValueDisplay: "$9,000.00",
    canSell: true,
    sellLabel: "Sell for $9,000.00",
    sellBlockedReason: null,
    canLease: true,
    leaseLabel: "Lease out",
    leaseBlockedReason: null,
    canEndLease: false,
    endLeaseLabel: "End lease",
  };
  return {
    ...base,
    dashboard: {
      ...base.dashboard,
      counts: { ...base.dashboard.counts, properties: 1 },
      resources: { ...base.dashboard.resources, cashDisplay: "$13,000.00" },
    },
    market: base.market.map((listing) =>
      listing.defId === "lantern_rentals" ? { ...listing, ownedCount: 1 } : listing,
    ),
    owned: [owned],
    summary: "1 property · $0.00 waiting to collect.",
  };
}

describe("PropertiesPage", () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it("shows the real property market with prices, income, districts, requirements and locked reasons", async () => {
    mocked.properties.mockResolvedValue(propertiesReadyScreen());
    renderPage();

    expect(await screen.findByRole("heading", { name: "Properties" })).toBeInTheDocument();
    const nav = screen.getByRole("navigation", { name: "Main" });
    expect(within(nav).getByRole("button", { name: "Properties" })).toHaveAttribute("aria-current", "page");

    expect(screen.getByText("You do not own a property yet.")).toBeInTheDocument();
    expect(screen.getByText("4 of 5 properties are open to you right now.")).toBeInTheDocument();
    expect(screen.getByText("$12,000.00")).toBeInTheDocument();
    expect(screen.getAllByText("$180.00/day").length).toBeGreaterThan(0);
    expect(screen.getByText("+$7.50/hr")).toBeInTheDocument();
    expect(screen.getByText("Can buy in: Lantern Quarter, Maple Heights, Cedar Grove")).toBeInTheDocument();

    const buy = screen.getByRole("button", { name: "Buy for $12,000.00" });
    expect(buy).toBeEnabled();
    const locked = screen.getAllByRole("button", { name: "Buy for $40,000.00" })[0];
    expect(locked).toBeDisabled();
    expect(
      screen.getAllByText("Rank: needs Runner — earn XP from jobs on the Start a Job screen (you are Associate)").length,
    ).toBeGreaterThan(0);
    // Walk-up is reachable now that Residential and Suburb districts exist.
    expect(screen.getByRole("button", { name: "Buy for $15,000.00" })).toBeEnabled();
    expect(screen.getByRole("region", { name: "Property listing: Walk-up Apartment" })).toHaveTextContent(
      "District: Maple Heights, Cedar Grove (Residential / Suburb)",
    );
    expect(screen.getByRole("button", { name: "Buy for $18,000.00" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Buy for $9,000.00" })).toBeEnabled();
  });

  it("buys a property through the engine and shows the ledger posting and owned property", async () => {
    mocked.properties.mockResolvedValue(propertiesReadyScreen());
    const result: BuyPropertyResult = {
      notice: {
        propertyId: "prop-1",
        defId: "lantern_rentals",
        name: "Lantern Rentals",
        districtName: "Lantern Quarter",
        title: "Bought Lantern Rentals",
        message: "Lantern Rentals in Lantern Quarter is yours for $12,000.00.",
        priceCents: 1_200_000,
        priceDisplay: "$12,000.00",
        incomePerDayDisplay: "$180.00/day",
        ledgerTxId: "property-1-buy",
        ledgerMemo: "Property purchase: Lantern Rentals",
        stateHash: "d".repeat(64),
      },
      screen: withOwned(),
    };
    mocked.buyProperty.mockResolvedValue(result);
    renderPage();

    fireEvent.click(await screen.findByRole("button", { name: "Buy for $12,000.00" }));

    expect(await screen.findByText("Bought Lantern Rentals")).toBeInTheDocument();
    expect(mocked.buyProperty).toHaveBeenCalledWith({
      propertyDefId: "lantern_rentals",
      districtId: "lantern_quarter",
    });
    const panel = screen.getByRole("status", { name: "Purchase result" });
    expect(panel).toHaveTextContent("Ledger entry property-1-buy");
    expect(panel).toHaveTextContent("Property purchase: Lantern Rentals");
    expect(screen.getAllByRole("heading", { name: "Lantern Rentals" }).length).toBeGreaterThan(0);
    expect(screen.getByText("Owned ×1")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Nothing to collect yet" })).toBeDisabled();
    expect(screen.getByText("4 of 5 properties are open to you right now.")).toBeInTheDocument();
  });

  it("collects income from an owned property through the engine", async () => {
    const initial = withOwned();
    const firstProperty = initial.owned[0]!;
    initial.owned = [
      {
        ...firstProperty,
        pendingCents: 18_000,
        pendingDisplay: "$180.00",
        canCollect: true,
        collectLabel: "Collect $180.00",
      },
    ];
    const refreshed = withOwned();
    mocked.properties.mockResolvedValueOnce(initial).mockResolvedValueOnce(refreshed);
    mocked.collectIncome.mockResolvedValue({
      notice: {
        targetId: "prop-1",
        targetName: "Lantern Rentals",
        title: "Collected $180.00",
        message: "$180.00 from Lantern Rentals moved to wallet through the ledger.",
        collectedCents: 18_000,
        collectedDisplay: "$180.00",
        destinationLabel: "Wallet",
        ledgerTxId: "collect-29966624-prop-1-18000",
        ledgerMemo: "Collect income: Lantern Rentals",
        stateHash: "e".repeat(64),
      },
      screen: refreshed as unknown as ipc.BusinessesScreen,
    });
    renderPage();

    fireEvent.click(await screen.findByRole("button", { name: "Collect $180.00" }));

    expect(await screen.findByText("Collected $180.00")).toBeInTheDocument();
    expect(mocked.collectIncome).toHaveBeenCalledWith({ targetKind: "property", targetId: "prop-1" });
    expect(screen.getByRole("status", { name: "Collection result" })).toHaveTextContent(
      "Ledger entry collect-29966624-prop-1-18000",
    );
    expect(mocked.properties).toHaveBeenCalledTimes(2);
    expect(await screen.findByRole("button", { name: "Nothing to collect yet" })).toBeDisabled();
  });

  it("shows the engine error in plain words when a purchase is rejected", async () => {
    mocked.properties.mockResolvedValue(propertiesReadyScreen());
    mocked.buyProperty.mockRejectedValue(new Error("Lantern Rentals costs $12,000.00. You have $400.00."));
    renderPage();

    fireEvent.click(await screen.findByRole("button", { name: "Buy for $12,000.00" }));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Lantern Rentals costs $12,000.00. You have $400.00.");
  });

  it("shows a plain error with retry when the screen cannot load", async () => {
    mocked.properties
      .mockRejectedValueOnce(new Error("We could not open your world."))
      .mockResolvedValueOnce(propertiesReadyScreen());
    renderPage();

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("We could not open your world.");
    fireEvent.click(screen.getByRole("button", { name: /try again/i }));
    expect(await screen.findByRole("heading", { name: "Properties" })).toBeInTheDocument();
  });

  it("leases a property, ends the lease and sells only after a clear confirm", async () => {
    const initial = withOwned();
    const first = initial.owned[0]!;
    const leasedScreen = {
      ...initial,
      owned: [
        {
          ...first,
          leased: true,
          statusLabel: "Leased",
          leaseRentCentsPerDay: 12_000,
          leaseRentDisplay: "$120.00/day",
          leaseDetail: "Leased for 7 days · rent posts at each day boundary.",
          canSell: false,
          sellBlockedReason: "This property is leased. End the lease before you sell it.",
          canLease: false,
          canEndLease: true,
        },
      ],
    };
    const soldScreen = { ...initial, owned: [], summary: "0 properties · $0.00 waiting to collect." };
    mocked.properties.mockResolvedValue(initial);
    mocked.leaseProperty.mockResolvedValue({
      notice: {
        action: "lease",
        propertyId: "prop-1",
        title: "Leased Lantern Rentals",
        message: "Leased for 7 days at $120.00/day.",
        amountDisplay: "$120.00/day",
        ledgerTxId: null,
        ledgerMemo: null,
        stateHash: "1".repeat(64),
      },
      screen: leasedScreen,
    });
    mocked.endPropertyLease.mockResolvedValue({
      notice: {
        action: "end_lease",
        propertyId: "prop-1",
        title: "Lease ended for Lantern Rentals",
        message: "The lease ended. Rent already posted stays in the holding account.",
        amountDisplay: null,
        ledgerTxId: null,
        ledgerMemo: null,
        stateHash: "2".repeat(64),
      },
      screen: initial,
    });
    mocked.sellProperty.mockResolvedValue({
      notice: {
        action: "sell",
        propertyId: "prop-1",
        title: "Sold Lantern Rentals",
        message: "You received $9,000.00 from the city account through the ledger.",
        amountDisplay: "$9,000.00",
        ledgerTxId: "property-prop-1-sell",
        ledgerMemo: "Property sale: Lantern Rentals",
        stateHash: "3".repeat(64),
      },
      screen: soldScreen,
    });
    renderPage();

    let card = await screen.findByRole("region", { name: "Owned property: Lantern Rentals" });
    fireEvent.click(within(card).getByRole("button", { name: "Lease out" }));
    expect(mocked.leaseProperty).toHaveBeenCalledWith({ propertyId: "prop-1" });
    expect(await screen.findByText("Leased Lantern Rentals")).toBeInTheDocument();
    expect(screen.getByRole("status", { name: "Property action result" })).toHaveTextContent("$120.00/day");
    card = screen.getByRole("region", { name: "Owned property: Lantern Rentals" });
    expect(within(card).getByRole("button", { name: "Sell for $9,000.00" })).toBeDisabled();
    expect(within(card).getByText("This property is leased. End the lease before you sell it.")).toBeInTheDocument();

    fireEvent.click(within(card).getByRole("button", { name: "End lease" }));
    expect(mocked.endPropertyLease).toHaveBeenCalledWith({ propertyId: "prop-1" });
    expect(await screen.findByText("Lease ended for Lantern Rentals")).toBeInTheDocument();
    card = screen.getByRole("region", { name: "Owned property: Lantern Rentals" });
    fireEvent.click(within(card).getByRole("button", { name: "Sell for $9,000.00" }));
    expect(within(card).getByRole("alertdialog", { name: "Confirm property sale" })).toHaveTextContent(
      "Sell Lantern Rentals for $9,000.00?",
    );
    expect(mocked.sellProperty).not.toHaveBeenCalled();
    fireEvent.click(within(card).getByRole("button", { name: /Confirm sell/ }));
    expect(mocked.sellProperty).toHaveBeenCalledWith({ propertyId: "prop-1" });
    expect(await screen.findByText("Sold Lantern Rentals")).toBeInTheDocument();
    expect(screen.getByRole("status", { name: "Property action result" })).toHaveTextContent(
      "Ledger entry property-prop-1-sell",
    );
  });
});
