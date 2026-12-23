import { fireEvent, render, screen } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";

import * as ipc from "../../lib/ipc";
import type { CollectResult } from "../../lib/ipc";
import { BusinessesPage } from "./BusinessesPage";
import { businessesReadyScreen } from "./testFixtures";

vi.mock("../../lib/ipc", () => ({
  businesses: vi.fn(),
  collectIncome: vi.fn(),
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
    expect(screen.getByRole("heading", { name: "Corner Bar" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Chop Shop" })).toBeInTheDocument();
    expect(screen.getAllByText("$604.00/day").length).toBeGreaterThan(0);
    expect(screen.getAllByText("+$25.17/hr").length).toBeGreaterThan(0);
    expect(screen.getAllByText("$1,740.00/day").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Active").length).toBe(2);
    expect(screen.getByText("You do not own a property yet.")).toBeInTheDocument();

    const collect = screen.getByRole("button", { name: "Collect $604.00" });
    expect(collect).toBeEnabled();
    const empty = screen.getByRole("button", { name: "Nothing to collect yet" });
    expect(empty).toBeDisabled();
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
    expect(await screen.findByRole("heading", { name: "Corner Bar" })).toBeInTheDocument();
  });
});
