import { fireEvent, render, screen, within } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";

import * as ipc from "../../lib/ipc";
import type { BusinessActionResult, CollectResult } from "../../lib/ipc";
import { BusinessesPage } from "./BusinessesPage";
import { businessesReadyScreen } from "./testFixtures";

vi.mock("../../lib/ipc", () => ({
  businesses: vi.fn(),
  collectIncome: vi.fn(),
  buyBusiness: vi.fn(),
  staffBusiness: vi.fn(),
  upgradeBusiness: vi.fn(),
}));

const mocked = vi.mocked(ipc);

function renderPage() {
  return render(
    <MemoryRouter initialEntries={["/businesses"]}>
      <BusinessesPage />
    </MemoryRouter>,
  );
}

describe("BusinessesPage", () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it("lists owned businesses with real income, pending balance, status pill and collect state", async () => {
    mocked.businesses.mockResolvedValue(businessesReadyScreen());
    renderPage();

    expect(await screen.findByRole("heading", { name: "Manage Business" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Businesses" })).toHaveAttribute("aria-current", "page");
    expect(screen.getAllByText("$604.00").length).toBeGreaterThan(0);
    const barCard = screen.getByRole("region", { name: "Business: Corner Bar" });
    expect(within(barCard).getByRole("heading", { name: "Corner Bar" })).toBeInTheDocument();
    expect(within(barCard).getByText("4 of 4 staff")).toBeInTheDocument();
    expect(within(barCard).getByText("Fully staffed. Daily income posts at the day boundary.")).toBeInTheDocument();
    expect(within(barCard).getByRole("button", { name: "Fully staffed" })).toBeDisabled();
    expect(within(barCard).getByRole("button", { name: "Upgrade to Tier 1" })).toBeEnabled();
    const shopCard = screen.getByRole("region", { name: "Business: Chop Shop" });
    expect(within(shopCard).getByRole("heading", { name: "Chop Shop" })).toBeInTheDocument();
    expect(within(shopCard).getByText("2 of 2 staff")).toBeInTheDocument();
    expect(screen.getAllByText("$604.00/day").length).toBeGreaterThan(0);
    expect(screen.getAllByText("+$25.17/hr").length).toBeGreaterThan(0);
    expect(screen.getAllByText("$1,740.00/day").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Active").length).toBe(2);
    expect(screen.getByText("You do not own a property yet.")).toBeInTheDocument();

    const collect = screen.getByRole("button", { name: "Collect $604.00" });
    expect(collect).toBeEnabled();
    const empty = screen.getByRole("button", { name: "Nothing to collect yet" });
    expect(empty).toBeDisabled();

    // Business market shows real listings with requirements in the shared job-screen words.
    expect(screen.getByRole("heading", { name: "Business Market" })).toBeInTheDocument();
    expect(screen.getByText("1 of 3 businesses are open to you right now.")).toBeInTheDocument();
    const market = screen.getByRole("region", { name: "Business listing: Sunset Laundromat" });
    expect(within(market).getByText("$8,000.00")).toBeInTheDocument();
    expect(within(market).getByText("$186.00/day at full staff")).toBeInTheDocument();
    expect(within(market).getByText("Needs 2 staff · opens with 0 staff · in Lantern Quarter")).toBeInTheDocument();
    expect(within(market).getByRole("button", { name: "Buy for $8,000.00" })).toBeEnabled();
    const locked = screen.getByRole("region", { name: "Business listing: Corner Bar" });
    expect(within(locked).getByRole("button", { name: "Buy for $50,000.00" })).toBeDisabled();
    expect(
      within(locked).getAllByText("Rank: needs Enforcer — earn XP from jobs on the Start a Job screen (you are Associate)").length,
    ).toBeGreaterThan(0);
    expect(
      within(locked).getAllByText("Price: $50,000.00 — you have $25,000.00. Collect income or do jobs first").length,
    ).toBeGreaterThan(0);
  });

  it("buys a business from the market through the engine and shows the ledger posting", async () => {
    mocked.businesses.mockResolvedValue(businessesReadyScreen());
    const initial = businessesReadyScreen();
    const bought = {
      ...initial,
      market: initial.market.map((listing) =>
        listing.defId === "sunset_laundromat" ? { ...listing, ownedCount: 1, buyLabel: "Owned ×1" } : listing,
      ),
      marketSummary: "1 of 3 businesses are open to you right now.",
    };
    const result: BusinessActionResult = {
      notice: {
        action: "buy",
        businessId: "biz-3",
        title: "Bought Sunset Laundromat",
        message: "Sunset Laundromat in Lantern Quarter is yours for $8,000.00. Hire staff to start earning.",
        amountDisplay: "$8,000.00",
        ledgerTxId: "business-3-buy",
        ledgerMemo: "Business purchase: Sunset Laundromat",
        stateHash: "f".repeat(64),
      },
      screen: bought,
    };
    mocked.buyBusiness.mockResolvedValue(result);
    renderPage();

    fireEvent.click(await screen.findByRole("button", { name: "Buy for $8,000.00" }));

    expect(mocked.buyBusiness).toHaveBeenCalledWith({
      businessDefId: "sunset_laundromat",
      districtId: "lantern_quarter",
    });
    expect(await screen.findByText("Bought Sunset Laundromat")).toBeInTheDocument();
    const panel = screen.getByRole("status", { name: "Business action result" });
    expect(panel).toHaveTextContent("Ledger entry business-3-buy");
    expect(panel).toHaveTextContent("Business purchase: Sunset Laundromat");
    expect(screen.getByRole("region", { name: "Business listing: Sunset Laundromat" })).toHaveTextContent("Owned ×1");
  });

  it("hires staff and upgrades a business through the engine", async () => {
    const base = businessesReadyScreen();
    const understaffed = {
      ...base.businesses[1]!,
      id: "biz-3",
      defId: "sunset_laundromat",
      name: "Sunset Laundromat",
      description: "Coin machines, cash-only signs and a back room nobody asks about.",
      districtName: "Lantern Quarter",
      ownerLabel: "Personal",
      thumbnailId: "sunset_laundromat",
      status: "understaffed",
      statusLabel: "Understaffed",
      incomePerDayCents: 0,
      incomePerDayDisplay: "No income",
      incomePerHourDisplay: "+$0.00/hr",
      purchaseDisplay: "$8,000.00",
      pendingCents: 0,
      pendingDisplay: "$0.00",
      canCollect: false,
      collectLabel: "Nothing to collect yet",
      destinationLabel: "Wallet",
      staff: 0,
      requiredStaff: 2,
      maxStaff: 6,
      staffDisplay: "0 of 2 staff",
      understaffed: true,
      statusDetail: "No staff hired yet, so this business posts no income.",
      payrollDisplay: "$0.00/day wages",
      hireStaffCostCents: 2_500,
      hireStaffCostDisplay: "$25.00 signing fee · paid from wallet",
      canHireStaff: true,
      hireStaffLabel: "Hire staff",
      hireStaffBlockedReason: null,
      nextTier: 1,
      tierMultiplierDisplay: "Tier 0 · x1.00 output",
      upgradeCostCents: 200_000,
      upgradeCostDisplay: "$2,000.00",
      canUpgrade: true,
      upgradeLabel: "Upgrade to Tier 1",
      upgradeBlockedReason: null,
    };
    const initial = { ...base, businesses: [base.businesses[0]!, understaffed] };
    const staffed = {
      ...initial,
      businesses: [
        base.businesses[0]!,
        {
          ...understaffed,
          staff: 1,
          staffDisplay: "1 of 2 staff",
          payrollDisplay: "$25.00/day wages",
          status: "operating",
          statusLabel: "Pending",
          statusDetail: "Understaffed (1 of 2), so daily income is scaled down.",
          incomePerDayCents: 9_300,
          incomePerDayDisplay: "$93.00/day",
          incomePerHourDisplay: "+$3.88/hr",
          hireStaffLabel: "Hire staff",
        },
      ],
    };
    const upgraded = {
      ...staffed,
      businesses: [
        base.businesses[0]!,
        {
          ...staffed.businesses[1]!,
          tier: 1,
          tierMultiplierDisplay: "Tier 1 · x1.25 output",
          incomePerDayCents: 11_625,
          incomePerDayDisplay: "$116.25/day",
          incomePerHourDisplay: "+$4.84/hr",
          upgradeLabel: "Upgrade to Tier 2",
          upgradeCostCents: 400_000,
          upgradeCostDisplay: "$4,000.00",
        },
      ],
    };
    mocked.businesses.mockResolvedValue(initial);
    mocked.staffBusiness
      .mockResolvedValueOnce({
        notice: {
          action: "staff",
          businessId: "biz-3",
          title: "Staff hired for Sunset Laundromat",
          message: "Paid $25.00 from your wallet. Sunset Laundromat now has 1 of 2 staff.",
          amountDisplay: "$25.00",
          ledgerTxId: "business-biz-3-staff-1",
          ledgerMemo: "Business staffing: Sunset Laundromat",
          stateHash: "1".repeat(64),
        },
        screen: staffed,
      });
    mocked.upgradeBusiness.mockResolvedValue({
      notice: {
        action: "upgrade",
        businessId: "biz-3",
        title: "Sunset Laundromat upgraded to Tier 1",
        message: "Paid $2,000.00 from your wallet. Sunset Laundromat now runs at x1.25 output.",
        amountDisplay: "$2,000.00",
        ledgerTxId: "business-biz-3-upgrade-1",
        ledgerMemo: "Business upgrade: Sunset Laundromat",
        stateHash: "3".repeat(64),
      },
      screen: upgraded,
    });
    renderPage();

    const card = await screen.findByRole("region", { name: "Business: Sunset Laundromat" });
    expect(within(card).getByText("No staff hired yet, so this business posts no income.")).toBeInTheDocument();
    expect(within(card).getByText("$25.00 signing fee · paid from wallet")).toBeInTheDocument();

    fireEvent.click(within(card).getByRole("button", { name: "Hire staff" }));
    expect(mocked.staffBusiness).toHaveBeenCalledWith({ businessId: "biz-3" });
    expect(await screen.findByText("Staff hired for Sunset Laundromat")).toBeInTheDocument();
    expect(screen.getByRole("status", { name: "Business action result" })).toHaveTextContent(
      "Ledger entry business-biz-3-staff-1",
    );
    expect(screen.getByRole("region", { name: "Business: Sunset Laundromat" })).toHaveTextContent("1 of 2 staff");

    fireEvent.click(
      within(screen.getByRole("region", { name: "Business: Sunset Laundromat" })).getByRole("button", {
        name: "Upgrade to Tier 1",
      }),
    );
    expect(mocked.upgradeBusiness).toHaveBeenCalledWith({ businessId: "biz-3" });
    expect(await screen.findByText("Sunset Laundromat upgraded to Tier 1")).toBeInTheDocument();
    expect(screen.getByRole("status", { name: "Business action result" })).toHaveTextContent(
      "Ledger entry business-biz-3-upgrade-1",
    );
    expect(screen.getByRole("region", { name: "Business: Sunset Laundromat" })).toHaveTextContent("Tier 1 · x1.25 output");
  });

  it("collects income through the engine and shows the ledger posting", async () => {
    mocked.businesses.mockResolvedValue(businessesReadyScreen());
    const initial = businessesReadyScreen();
    const updated = {
      ...initial,
      businesses: initial.businesses.map((business) =>
        business.id === "biz-corner-bar"
          ? {
              ...business,
              pendingCents: 0,
              pendingDisplay: "$0.00",
              canCollect: false,
              collectLabel: "Nothing to collect yet",
            }
          : business,
      ),
      summary: "2 businesses · 0 properties · $0.00 waiting to collect.",
      totalPendingDisplay: "$0.00",
    };
    const result: CollectResult = {
      notice: {
        targetId: "biz-corner-bar",
        targetName: "Corner Bar",
        title: "Collected $604.00",
        message: "$604.00 from Corner Bar moved to wallet through the ledger.",
        collectedCents: 60_400,
        collectedDisplay: "$604.00",
        destinationLabel: "Wallet",
        ledgerTxId: "collect-29966581-biz-corner-bar-60400",
        ledgerMemo: "Collect income: Corner Bar",
        stateHash: "b".repeat(64),
      },
      screen: updated,
    };
    mocked.collectIncome.mockResolvedValue(result);
    renderPage();

    fireEvent.click(await screen.findByRole("button", { name: "Collect $604.00" }));

    expect(await screen.findByText("Collected $604.00")).toBeInTheDocument();
    expect(mocked.collectIncome).toHaveBeenCalledWith({
      targetKind: "business",
      targetId: "biz-corner-bar",
    });
    const panel = screen.getByRole("status", { name: "Collection result" });
    expect(panel).toHaveTextContent("Ledger entry collect-29966581-biz-corner-bar-60400");
    expect(panel).toHaveTextContent("Collect income: Corner Bar");
    const buttons = screen.getAllByRole("button", { name: "Nothing to collect yet" });
    expect(buttons).toHaveLength(2);
    for (const button of buttons) {
      expect(button).toBeDisabled();
    }
  });

  it("shows the engine error in plain words when a collection is rejected", async () => {
    mocked.businesses.mockResolvedValue(businessesReadyScreen());
    mocked.collectIncome.mockRejectedValue(
      new Error("There is no income to collect from Corner Bar yet."),
    );
    renderPage();

    fireEvent.click(await screen.findByRole("button", { name: "Collect $604.00" }));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("There is no income to collect from Corner Bar yet.");
  });

  it("shows a plain error with retry when the screen cannot load", async () => {
    mocked.businesses
      .mockRejectedValueOnce(new Error("We could not open your world."))
      .mockResolvedValueOnce(businessesReadyScreen());
    renderPage();

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("We could not open your world.");
    fireEvent.click(screen.getByRole("button", { name: /try again/i }));
    expect((await screen.findAllByRole("heading", { name: "Corner Bar" })).length).toBeGreaterThan(0);
  });
});
