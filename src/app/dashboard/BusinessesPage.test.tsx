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
  sellBusiness: vi.fn(),
  closeBusiness: vi.fn(),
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
    expect(screen.getAllByText("$880.80").length).toBeGreaterThan(0);
    const barCard = screen.getByRole("region", { name: "Business: Corner Bar" });
    expect(within(barCard).getByRole("heading", { name: "Corner Bar" })).toBeInTheDocument();
    expect(within(barCard).getByText("4 of 10 staff")).toBeInTheDocument();
    expect(
      within(barCard).getByText(
        "Fully staffed for full output: 4 of 10 staff, with 4 needed. Daily income posts at the day boundary. You can hire up to 10 staff for role effects.",
      ),
    ).toBeInTheDocument();
    expect(within(barCard).getByText("Front of House")).toBeInTheDocument();
    expect(within(barCard).getByText("This role is full (4 of 4).")).toBeInTheDocument();
    expect(within(barCard).getByRole("button", { name: "Hire Front of House" })).toBeDisabled();
    expect(within(barCard).getByRole("button", { name: "Hire Muscle" })).toBeEnabled();
    expect(within(barCard).getByRole("button", { name: "Upgrade to Tier 1" })).toBeEnabled();
    const shopCard = screen.getByRole("region", { name: "Business: Chop Shop" });
    expect(within(shopCard).getByRole("heading", { name: "Chop Shop" })).toBeInTheDocument();
    expect(within(shopCard).getByText("2 of 6 staff")).toBeInTheDocument();
    expect(screen.getAllByText("$808.80/day").length).toBeGreaterThan(0);
    expect(screen.getAllByText("+$33.70/hr").length).toBeGreaterThan(0);
    expect(screen.getAllByText("$1,900.00/day").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Active").length).toBe(2);
    expect(screen.getByText("You do not own a property yet.")).toBeInTheDocument();

    const collect = screen.getByRole("button", { name: "Collect $880.80" });
    expect(collect).toBeEnabled();
    const empty = screen.getByRole("button", { name: "Nothing to collect yet" });
    expect(empty).toBeDisabled();

    // Business market shows real listings with requirements in the shared job-screen words.
    expect(screen.getByRole("heading", { name: "Business Market" })).toBeInTheDocument();
    expect(screen.getByText("1 of 3 businesses are open to you right now.")).toBeInTheDocument();
    const market = screen.getByRole("region", { name: "Business listing: Sunset Laundromat" });
    expect(within(market).getByText("$8,000.00")).toBeInTheDocument();
    expect(within(market).getByText("$210.60/day at full staff")).toBeInTheDocument();
    expect(within(market).getByText("Needs 2 staff · max 6 · opens with 0 staff · in Lantern Quarter")).toBeInTheDocument();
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
      staffDisplay: "0 of 6 staff",
      understaffed: true,
      statusDetail: "No staff hired yet, so this business posts no income.",
      payrollDisplay: "$0.00/day wages",
      roles: [
        {
          roleId: "front_of_house",
          name: "Front of House",
          description: "Runs the floor and keeps paying customers coming back.",
          effectDisplay: "+5% revenue per hire",
          wageCentsPerDay: 1_800,
          wageDisplay: "$18.00/day",
          staff: 0,
          maxStaff: 4,
          signingFeeCents: 2_500,
          signingFeeDisplay: "$25.00 signing fee · paid from wallet",
          canHire: true,
          hireLabel: "Hire Front of House",
          blockedReason: null,
        },
      ],
      saleValueCents: 600_000,
      saleValueDisplay: "$6,000.00",
      canSell: true,
      sellLabel: "Sell for $6,000.00",
      sellBlockedReason: null,
      canClose: true,
      closeLabel: "Close business",
      closeBlockedReason: null,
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
          staffDisplay: "1 of 6 staff",
          payrollDisplay: "$18.00/day wages",
          status: "operating",
          statusLabel: "Pending",
          statusDetail: "Understaffed (1 of 2), so daily income is scaled down.",
          incomePerDayCents: 9_300,
          incomePerDayDisplay: "$93.00/day",
          incomePerHourDisplay: "+$3.88/hr",
          roles: [
            {
              ...understaffed.roles[0]!,
              staff: 1,
              canHire: true,
              blockedReason: null,
              signingFeeDisplay: "$25.00 signing fee · paid from wallet",
            },
          ],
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

    fireEvent.click(within(card).getByRole("button", { name: "Hire Front of House" }));
    expect(mocked.staffBusiness).toHaveBeenCalledWith({ businessId: "biz-3", roleId: "front_of_house" });
    expect(await screen.findByText("Staff hired for Sunset Laundromat")).toBeInTheDocument();
    expect(screen.getByRole("status", { name: "Business action result" })).toHaveTextContent(
      "Ledger entry business-biz-3-staff-1",
    );
    expect(screen.getByRole("region", { name: "Business: Sunset Laundromat" })).toHaveTextContent("1 of 6 staff");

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
        title: "Collected $880.80",
        message: "$880.80 from Corner Bar moved to wallet through the ledger.",
        collectedCents: 60_400,
        collectedDisplay: "$880.80",
        destinationLabel: "Wallet",
        ledgerTxId: "collect-29966581-biz-corner-bar-88080",
        ledgerMemo: "Collect income: Corner Bar",
        stateHash: "b".repeat(64),
      },
      screen: updated,
    };
    mocked.collectIncome.mockResolvedValue(result);
    renderPage();

    fireEvent.click(await screen.findByRole("button", { name: "Collect $880.80" }));

    expect(await screen.findByText("Collected $880.80")).toBeInTheDocument();
    expect(mocked.collectIncome).toHaveBeenCalledWith({
      targetKind: "business",
      targetId: "biz-corner-bar",
    });
    const panel = screen.getByRole("status", { name: "Collection result" });
    expect(panel).toHaveTextContent("Ledger entry collect-29966581-biz-corner-bar-88080");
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

    fireEvent.click(await screen.findByRole("button", { name: "Collect $880.80" }));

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

  it("sells and closes businesses only after a clear confirm", async () => {
    const base = businessesReadyScreen();
    mocked.businesses.mockResolvedValue(base);
    mocked.sellBusiness.mockResolvedValue({
      notice: {
        action: "sell",
        businessId: "biz-corner-bar",
        title: "Sold Corner Bar",
        message: "You received $37,500.00 plus $880.80 waiting income in your wallet.",
        amountDisplay: "$37,500.00",
        ledgerTxId: "business-biz-corner-bar-sell",
        ledgerMemo: "Business sale: Corner Bar",
        stateHash: "1".repeat(64),
      },
      screen: { ...base, businesses: base.businesses.filter((business) => business.id !== "biz-corner-bar") },
    });
    mocked.closeBusiness.mockResolvedValue({
      notice: {
        action: "close",
        businessId: "biz-chop-shop",
        title: "Closed Chop Shop",
        message: "Closed Chop Shop permanently. No sale payout was paid.",
        amountDisplay: null,
        ledgerTxId: null,
        ledgerMemo: null,
        stateHash: "2".repeat(64),
      },
      screen: { ...base, businesses: base.businesses.filter((business) => business.id !== "biz-chop-shop") },
    });
    renderPage();

    const bar = await screen.findByRole("region", { name: "Business: Corner Bar" });
    fireEvent.click(within(bar).getByRole("button", { name: "Sell for $37,500.00" }));
    expect(within(bar).getByRole("alertdialog", { name: "Confirm sale" })).toHaveTextContent(
      "Sell Corner Bar for $37,500.00?",
    );
    expect(mocked.sellBusiness).not.toHaveBeenCalled();
    fireEvent.click(within(bar).getByRole("button", { name: /Confirm sell/ }));
    expect(mocked.sellBusiness).toHaveBeenCalledWith({ businessId: "biz-corner-bar" });
    expect(await screen.findByText("Sold Corner Bar")).toBeInTheDocument();
    expect(screen.getByRole("status", { name: "Business action result" })).toHaveTextContent(
      "Ledger entry business-biz-corner-bar-sell",
    );

    const shop = screen.getByRole("region", { name: "Business: Chop Shop" });
    fireEvent.click(within(shop).getByRole("button", { name: "Close business" }));
    const dialog = within(shop).getByRole("alertdialog", { name: "Confirm close" });
    expect(dialog).toHaveTextContent("Close Chop Shop permanently?");
    expect(dialog).toHaveTextContent("There is no sale payout.");
    fireEvent.click(within(shop).getByRole("button", { name: /Confirm close/ }));
    expect(mocked.closeBusiness).toHaveBeenCalledWith({ businessId: "biz-chop-shop" });
    expect(await screen.findByText("Closed Chop Shop")).toBeInTheDocument();
  });

  it("groups the market by industry and filters the listings", async () => {
    mocked.businesses.mockResolvedValue(businessesReadyScreen());
    renderPage();

    expect(await screen.findByRole("heading", { name: "Business Market" })).toBeInTheDocument();
    const filter = screen.getByRole("group", { name: "Filter business market by industry" });
    expect(within(filter).getByRole("button", { name: "All · 3" })).toHaveAttribute("aria-pressed", "true");
    expect(within(filter).getByRole("button", { name: "Retail · 1" })).toBeInTheDocument();
    expect(within(filter).getByRole("button", { name: "Hospitality · 1" })).toBeInTheDocument();
    expect(within(filter).getByRole("button", { name: "Contraband · 1" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Retail" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Hospitality" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Contraband" })).toBeInTheDocument();

    fireEvent.click(within(filter).getByRole("button", { name: "Retail · 1" }));
    expect(within(filter).getByRole("button", { name: "Retail · 1" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByRole("region", { name: "Business listing: Sunset Laundromat" })).toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Business listing: Corner Bar" })).not.toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Business listing: Chop Shop" })).not.toBeInTheDocument();

    fireEvent.click(within(filter).getByRole("button", { name: "All · 3" }));
    expect(screen.getByRole("region", { name: "Business listing: Corner Bar" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Business listing: Chop Shop" })).toBeInTheDocument();
  });
});
