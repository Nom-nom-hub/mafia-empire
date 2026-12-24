import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";

import * as ipc from "../../lib/ipc";
import type { ClaimDistrictResult, DashboardView } from "../../lib/ipc";
import { TerritoryPage } from "./TerritoryPage";
import { dashboardView, readyState } from "./testFixtures";

vi.mock("../../lib/ipc", () => ({
  dashboard: vi.fn(),
  claimDistrict: vi.fn(),
  hireGuard: vi.fn(),
}));

const mocked = vi.mocked(ipc);

function renderPage() {
  return render(
    <MemoryRouter initialEntries={["/territory"]}>
      <TerritoryPage />
    </MemoryRouter>,
  );
}

function claimedHarborDashboard(): DashboardView {
  const base = dashboardView();
  return dashboardView({
    territory: {
      ...base.territory,
      shareBps: 3_000,
      shareDisplay: "30.0%",
      controlledDistricts: 2,
      summary: "Your crew controls 2 of 2 districts in Vesper Bay. Rival crews hold the rest.",
      districts: base.territory.districts.map((district) =>
        district.id === "harbor_row"
          ? {
              ...district,
              controllerName: "Vito Moretti Family",
              controlledByPlayer: true,
              controllerRivalId: null,
              controllerCrestColor: null,
              controlBps: 10_000,
              canClaim: false,
              claimBlockReason: "Your crew already controls Harbor Row.",
            }
          : district,
      ),
      rivals: base.territory.rivals.map((rival) =>
        rival.id === "ai-org-1"
          ? {
              ...rival,
              ownedDistrictIds: [],
              ownedDistrictNames: [],
              districtsHeld: 0,
              treasuryCents: rival.treasuryCents - 4_500_000,
              treasuryDisplay: "$117,000.00",
            }
          : rival,
      ),
    },
  });
}

function guardedLanternDashboard(): DashboardView {
  const base = dashboardView();
  return dashboardView({
    territory: {
      ...base.territory,
      districts: base.territory.districts.map((district) =>
        district.id === "lantern_quarter"
          ? {
              ...district,
              guards: 1,
              defenseScore: 44,
              defenseBreakdown:
                "crew muscle 10 (home district) + 1 player business (9) + 0 upgrade tiers (0) + 1 guard (25) = 44 defence.",
              canGuard: true,
              riskLevel: "medium",
              riskLabel: "Some risk",
            }
          : district,
      ),
      exposure: base.territory.exposure.map((entry) =>
        entry.districtId === "lantern_quarter"
          ? {
              ...entry,
              guards: 1,
              defenseScore: 44,
              riskScore: 51,
              riskLevel: "medium",
              riskLabel: "Some risk",
              canGuard: true,
            }
          : entry,
      ),
    },
  });
}

describe("TerritoryPage city map", () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it("shows district tiles with controller, share, legend and claim state", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    renderPage();

    expect(await screen.findByRole("heading", { name: "City Map" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Territory" })).toHaveAttribute("aria-current", "page");
    const overview = screen.getByRole("region", { name: "City map overview" });
    expect(within(overview).getByText("Vesper Bay · 25.0% share")).toBeInTheDocument();
    expect(within(overview).getByText("City share").parentElement).toHaveTextContent("25.0%");
    expect(within(overview).queryByText("100.0%")).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "How Territory Works" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Legend" })).toBeInTheDocument();
    expect(screen.getByText("Your crew controls the district")).toBeInTheDocument();

    const lantern = screen.getByRole("region", { name: "District tile: Lantern Quarter" });
    expect(within(lantern).getByRole("heading", { name: "Lantern Quarter" })).toBeInTheDocument();
    expect(within(lantern).getByText("Nightlife")).toBeInTheDocument();
    expect(within(lantern).getByText("Your crew")).toBeInTheDocument();
    expect(within(lantern).getByText("Vito Moretti Family")).toBeInTheDocument();
    expect(within(lantern).getByText("50%")).toBeInTheDocument();
    expect(within(lantern).getByText("$55,000.00")).toBeInTheDocument();
    expect(within(lantern).getByText("12.0%")).toBeInTheDocument();
    expect(within(lantern).getByText("Borders: Harbor Row, Maple Heights")).toBeInTheDocument();
    expect(within(lantern).getByRole("button", { name: "Claim" })).toBeDisabled();
    expect(within(lantern).getByText("Guards 0/3")).toBeInTheDocument();
    expect(within(lantern).getByText("High risk")).toBeInTheDocument();
    expect(within(lantern).getByRole("button", { name: "Hire Rookie · $500.00" })).toBeEnabled();
    expect(
      within(lantern).getByText("Your crew already controls Lantern Quarter."),
    ).toBeInTheDocument();

    const harbor = screen.getByRole("region", { name: "District tile: Harbor Row" });
    expect(within(harbor).getByText("Docks")).toBeInTheDocument();
    expect(within(harbor).getByText("Rival crew")).toBeInTheDocument();
    expect(within(harbor).getByText("Vesper Dockers")).toBeInTheDocument();
    expect(within(harbor).getByText("65%")).toBeInTheDocument();
    expect(within(harbor).getByText("$45,000.00")).toBeInTheDocument();
    expect(within(harbor).getByText("11.0%")).toBeInTheDocument();
    expect(within(harbor).getByText("+2.5%")).toBeInTheDocument();
    expect(within(harbor).getByRole("button", { name: "Claim · $45,000.00" })).toBeEnabled();
    expect(within(harbor).getByText("Cautious")).toBeInTheDocument();
    expect(within(harbor).getByText("Neutral stance")).toBeInTheDocument();

    const rivals = screen.getByRole("region", { name: "Rivals" });
    expect(within(rivals).getByRole("listitem", { name: "Rival: Vesper Dockers" })).toBeInTheDocument();
    expect(within(rivals).getByRole("listitem", { name: "Rival: Crimson Court" })).toBeInTheDocument();
    expect(within(rivals).getByRole("listitem", { name: "Rival: Greenbelt Ring" })).toBeInTheDocument();
    for (const name of ["Vesper Dockers", "Crimson Court", "Greenbelt Ring"]) {
      expect(within(rivals).getByText(name)).not.toHaveClass("truncate");
    }
    expect(within(rivals).getAllByText("Cautious").length).toBeGreaterThan(0);
    expect(within(rivals).getByText("Aggressive")).toBeInTheDocument();
    expect(within(rivals).getByRole("button", { name: "Open Wars" })).toBeInTheDocument();
    expect(within(rivals).getAllByRole("listitem")).toHaveLength(5);
  });

  it("stations a guard from the Lantern Quarter tile and refreshes the map", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    mocked.hireGuard.mockResolvedValue({
      notice: {
        action: "guard",
        districtId: "lantern_quarter",
        districtName: "Lantern Quarter",
        title: "Guard hired",
        message:
          "Hired Marco Bellini (Rookie) for Lantern Quarter for $500.00. Guard posts: 1 of 3. The daily wage is $90.00/day, paid from your wallet at each day boundary. Raid defence is now 44.",
        guards: 1,
        maxGuards: 3,
        defenseScore: 44,
        guardWageCents: 9_000,
        guardWageDisplay: "$90.00/day",
        guardId: "guard-1",
        guardName: "Marco Bellini",
        tier: 1,
        tierLabel: "Rookie",
        hireCostCents: 50_000,
        hireCostDisplay: "$500.00",
        stateHash: "g".repeat(64),
      },
      dashboard: guardedLanternDashboard(),
    });
    renderPage();

    const lantern = await screen.findByRole("region", { name: "District tile: Lantern Quarter" });
    fireEvent.click(within(lantern).getByRole("button", { name: "Hire Rookie · $500.00" }));
    await waitFor(() => {
      expect(mocked.hireGuard).toHaveBeenCalledWith({ districtId: "lantern_quarter", tier: 1 });
    });
    const updated = screen.getByRole("region", { name: "District tile: Lantern Quarter" });
    expect(within(updated).getByText("Guards 1/3")).toBeInTheDocument();
    expect(within(updated).getByText("Some risk")).toBeInTheDocument();
    expect(within(updated).getByText("Defence 44")).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("Hired Marco Bellini (Rookie) for Lantern Quarter");
  });

  it("claims a district after a confirm dialog that states the cost", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    const result: ClaimDistrictResult = {
      notice: {
        action: "claim",
        districtId: "harbor_row",
        districtName: "Harbor Row",
        title: "District claimed",
        message: "Harbor Row is now under your crew's control for $45,000.00.",
        costCents: 4_500_000,
        costDisplay: "$45,000.00",
        ledgerTxId: "district-claim-20360360-harbor_row",
        ledgerMemo: "District claim: Harbor Row",
        stateHash: "a".repeat(64),
      },
      dashboard: claimedHarborDashboard(),
    };
    mocked.claimDistrict.mockResolvedValue(result);
    renderPage();

    const harbor = await screen.findByRole("region", { name: "District tile: Harbor Row" });
    fireEvent.click(within(harbor).getByRole("button", { name: "Claim · $45,000.00" }));

    const dialog = screen.getByRole("dialog", { name: "Confirm district claim" });
    expect(within(dialog).getByRole("heading", { name: "Claim Harbor Row?" })).toBeInTheDocument();
    expect(within(dialog).getAllByText("$45,000.00").length).toBeGreaterThan(0);
    expect(within(dialog).getByText(/moves from Vesper Dockers to your crew/)).toBeInTheDocument();
    expect(within(dialog).getByText(/One district claim is allowed per tick/)).toBeInTheDocument();

    fireEvent.click(within(dialog).getByRole("button", { name: "Confirm claim · $45,000.00" }));

    await waitFor(() => {
      expect(mocked.claimDistrict).toHaveBeenCalledWith({ districtId: "harbor_row" });
    });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: "Confirm district claim" })).not.toBeInTheDocument();
    });
    const updated = screen.getByRole("region", { name: "District tile: Harbor Row" });
    expect(within(updated).getByText("Your crew")).toBeInTheDocument();
    expect(within(updated).getByRole("button", { name: "Claim" })).toBeDisabled();
    expect(screen.getByRole("status")).toHaveTextContent(
      "Harbor Row is now under your crew's control for $45,000.00.",
    );
  });

  it("shows the engine refusal inside the dialog and keeps the map unchanged", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    mocked.claimDistrict.mockRejectedValue(
      new Error(
        "world error: Harbor Row can not be claimed yet. Claim cost: $45,000.00 — you have $25,000.00. Collect income or do jobs first",
      ),
    );
    renderPage();

    const harbor = await screen.findByRole("region", { name: "District tile: Harbor Row" });
    fireEvent.click(within(harbor).getByRole("button", { name: "Claim · $45,000.00" }));
    const dialog = screen.getByRole("dialog", { name: "Confirm district claim" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Confirm claim · $45,000.00" }));

    expect(await within(dialog).findByRole("alert")).toHaveTextContent("can not be claimed yet");
    expect(screen.getByRole("dialog", { name: "Confirm district claim" })).toBeInTheDocument();
    expect(within(harbor).getByText("Rival crew")).toBeInTheDocument();
  });

  it("offers a clear error and retry when the engine call fails", async () => {
    mocked.dashboard.mockRejectedValueOnce(new Error("engine offline"));
    renderPage();
    expect(await screen.findByText("engine offline")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "We could not open the city map" })).toBeInTheDocument();
    mocked.dashboard.mockResolvedValue(readyState());
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("heading", { name: "City Map" })).toBeInTheDocument();
  });
});
