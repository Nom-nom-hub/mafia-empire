import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";

import * as ipc from "../../lib/ipc";
import type { ClaimDistrictResult, DashboardView, DistrictDetailView } from "../../lib/ipc";
import { DistrictDetailPage } from "./DistrictDetailPage";
import { dashboardView, readyState, rivalsFixture } from "./testFixtures";

vi.mock("../../lib/ipc", () => ({
  dashboard: vi.fn(),
  districtDetail: vi.fn(),
  claimDistrict: vi.fn(),
  guardDistrict: vi.fn(),
}));

const mocked = vi.mocked(ipc);

function renderPage(id = "harbor_row") {
  return render(
    <MemoryRouter initialEntries={[`/territory/${id}`]}>
      <Routes>
        <Route path="/territory/:districtId" element={<DistrictDetailPage />} />
      </Routes>
    </MemoryRouter>,
  );
}

function harborDistrict() {
  const base = dashboardView().territory.districts.find((district) => district.id === "harbor_row");
  if (!base) {
    throw new Error("fixture district missing");
  }
  return base;
}

function initialDetail(): DistrictDetailView {
  return {
    district: harborDistrict(),
    businesses: [
      {
        defId: "harbor_watch",
        name: "Harbor Watch Services",
        industryLabel: "Protection",
        minRankLabel: "Associate",
        priceDisplay: "$18,000.00",
        ownedHere: false,
      },
      {
        defId: "chop_shop",
        name: "Chop Shop",
        industryLabel: "Contraband",
        minRankLabel: "Runner",
        priceDisplay: "$30,000.00",
        ownedHere: false,
      },
    ],
    properties: [
      {
        defId: "harbor_warehouse",
        name: "Harbor Row Warehouse",
        classLabel: "Warehouse",
        priceDisplay: "$65,000.00",
        incomeDisplay: "$300.00/day",
        ownedHere: false,
      },
    ],
    history: [
      {
        atTick: 28_080_000,
        timeLabel: "just now",
        fromController: "Vesper Dockers",
        toController: "Vito Moretti Family",
        costDisplay: "$45,000.00",
      },
    ],
    historySummary: "1 control change recorded.",
    rivals: rivalsFixture(),
    controllingRival: rivalsFixture()[0] ?? null,
  };
}

function claimedHarborDashboard(): DashboardView {
  const base = dashboardView();
  return dashboardView({
    territory: {
      ...base.territory,
      shareBps: 3_000,
      shareDisplay: "30.0%",
      controlledDistricts: 2,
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
          ? { ...rival, ownedDistrictIds: [], ownedDistrictNames: [], districtsHeld: 0 }
          : rival,
      ),
    },
    counts: { ...base.counts },
    player: { ...base.player },
    character: { ...base.character },
  });
}

function claimedDetail(): DistrictDetailView {
  const detail = initialDetail();
  return {
    ...detail,
    district: {
      ...harborDistrict(),
      controllerName: "Vito Moretti Family",
      controlledByPlayer: true,
      controllerRivalId: null,
      controllerCrestColor: null,
      controlBps: 10_000,
      canClaim: false,
      claimBlockReason: "Your crew already controls Harbor Row.",
    },
    rivals: detail.rivals.map((rival) =>
      rival.id === "ai-org-1" ? { ...rival, ownedDistrictIds: [], ownedDistrictNames: [], districtsHeld: 0 } : rival,
    ),
    controllingRival: null,
    history: [
      {
        atTick: 28_080_001,
        timeLabel: "just now",
        fromController: "Vesper Dockers",
        toController: "Vito Moretti Family",
        costDisplay: "$45,000.00",
      },
      ...detail.history,
    ],
    historySummary: "2 control changes recorded.",
  };
}

describe("DistrictDetailPage", () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it("shows the district, adjacency bonus, businesses, properties and history", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    mocked.districtDetail.mockResolvedValue(initialDetail());
    renderPage();

    expect(await screen.findByRole("heading", { name: "Harbor Row", level: 1 })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Territory" })).toHaveAttribute("aria-current", "page");
    expect(screen.getByRole("heading", { name: "Adjacency Effect" })).toBeInTheDocument();
    expect(
      screen.getByText(
        "Your crew controls 1 bordering district (Lantern Quarter): +2.5% business opportunity.",
      ),
    ).toBeInTheDocument();
    expect(screen.getAllByText("+2.5%").length).toBeGreaterThan(0);
    expect(screen.getByText("Lantern Quarter", { selector: ".pill" })).toBeInTheDocument();

    const watch = screen.getByRole("region", { name: "District business: Harbor Watch Services" });
    expect(within(watch).getByText("Protection")).toBeInTheDocument();
    expect(within(watch).getByText("Associate or higher · $18,000.00")).toBeInTheDocument();
    const shop = screen.getByRole("region", { name: "District business: Chop Shop" });
    expect(within(shop).getByText("Contraband")).toBeInTheDocument();

    const warehouse = screen.getByRole("region", { name: "District property: Harbor Row Warehouse" });
    expect(within(warehouse).getByText("Warehouse")).toBeInTheDocument();
    expect(within(warehouse).getByText("$65,000.00")).toBeInTheDocument();
    expect(within(warehouse).getByText("$300.00/day")).toBeInTheDocument();

    const history = screen.getByRole("region", { name: "Control history" });
    expect(within(history).getByText("Vesper Dockers → Vito Moretti Family")).toBeInTheDocument();
    expect(within(history).getByText("Claim paid $45,000.00 · tick 28080000")).toBeInTheDocument();
    expect(within(history).getByText("1 control change recorded.")).toBeInTheDocument();

    // Rival ownership, stance and compact Rivals panel.
    expect(screen.getByText(/Cautious · prefers Docks · Neutral stance/)).toBeInTheDocument();
    expect(screen.getByText("Rival stance")).toBeInTheDocument();
    const rivals = screen.getByRole("region", { name: "Rivals" });
    expect(within(rivals).getAllByRole("listitem")).toHaveLength(5);
    const dockers = within(rivals).getByRole("listitem", { name: "Rival: Vesper Dockers" });
    expect(within(dockers).getByText("Cautious")).toBeInTheDocument();
    expect(within(dockers).getByText("Neutral")).toBeInTheDocument();
    expect(within(rivals).getByRole("button", { name: "Open Wars" })).toBeInTheDocument();
  });

  it("claims from the detail screen after a confirm dialog and refreshes history", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    mocked.districtDetail.mockResolvedValueOnce(initialDetail()).mockResolvedValueOnce(claimedDetail());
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
        stateHash: "b".repeat(64),
      },
      dashboard: claimedHarborDashboard(),
    };
    mocked.claimDistrict.mockResolvedValue(result);
    renderPage();

    fireEvent.click(await screen.findByRole("button", { name: "Claim · $45,000.00" }));
    const dialog = screen.getByRole("dialog", { name: "Confirm district claim" });
    expect(within(dialog).getByRole("heading", { name: "Claim Harbor Row?" })).toBeInTheDocument();
    expect(within(dialog).getAllByText("$45,000.00").length).toBeGreaterThan(0);
    fireEvent.click(within(dialog).getByRole("button", { name: "Confirm claim · $45,000.00" }));

    await waitFor(() => {
      expect(mocked.claimDistrict).toHaveBeenCalledWith({ districtId: "harbor_row" });
    });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: "Confirm district claim" })).not.toBeInTheDocument();
    });
    expect((await screen.findAllByText("Your crew already controls Harbor Row.")).length).toBeGreaterThan(0);
    expect(screen.getByText("2 control changes recorded.")).toBeInTheDocument();
    expect(mocked.districtDetail).toHaveBeenCalledTimes(2);
    expect(screen.getByRole("status")).toHaveTextContent(
      "Harbor Row is now under your crew's control for $45,000.00.",
    );
  });

  it("shows guard defence maths and stations a guard on an owned district", async () => {
    const base = dashboardView();
    const lanternDistrict = base.territory.districts.find((district) => district.id === "lantern_quarter");
    if (!lanternDistrict) {
      throw new Error("fixture district missing");
    }
    const lanternDetail: DistrictDetailView = {
      district: lanternDistrict,
      businesses: [],
      properties: [],
      history: [
        {
          atTick: 28_080_000,
          timeLabel: "just now",
          fromController: "Crimson Court",
          toController: "Vito Moretti Family",
          costDisplay: "$0.00",
        },
      ],
      historySummary: "1 control change recorded.",
      rivals: rivalsFixture(),
      controllingRival: null,
    };
    const guardedDashboard = dashboardView({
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
              }
            : district,
        ),
      },
    });
    const guardedDetail: DistrictDetailView = {
      ...lanternDetail,
      district: guardedDashboard.territory.districts.find((district) => district.id === "lantern_quarter")!,
    };
    mocked.dashboard.mockResolvedValue(readyState());
    mocked.districtDetail.mockResolvedValueOnce(lanternDetail).mockResolvedValueOnce(guardedDetail);
    mocked.guardDistrict.mockResolvedValue({
      notice: {
        action: "guard",
        districtId: "lantern_quarter",
        districtName: "Lantern Quarter",
        title: "Guard stationed",
        message:
          "Stationed a guard in Lantern Quarter. Guard posts: 1 of 3. Each guard costs $90.00/day, paid from your wallet at each day boundary. Raid defence is now 44.",
        guards: 1,
        maxGuards: 3,
        defenseScore: 44,
        guardWageCents: 9_000,
        guardWageDisplay: "$90.00/day",
        stateHash: "h".repeat(64),
      },
      dashboard: guardedDashboard,
    });
    renderPage("lantern_quarter");

    expect(await screen.findByRole("heading", { name: "Guards & Raid Defence" })).toBeInTheDocument();
    const panel = screen.getByRole("region", { name: "District guards" });
    expect(within(panel).getByText("0 of 3")).toBeInTheDocument();
    expect(within(panel).getByText("High risk")).toBeInTheDocument();
    expect(within(panel).getByText("19")).toBeInTheDocument();
    expect(screen.getByText("Taken by raid · tick 28080000")).toBeInTheDocument();
    fireEvent.click(within(panel).getByRole("button", { name: "Station guard · $90.00/day" }));

    await waitFor(() => {
      expect(mocked.guardDistrict).toHaveBeenCalledWith({ districtId: "lantern_quarter" });
    });
    await waitFor(() => {
      expect(within(screen.getByRole("region", { name: "District guards" })).getByText("1 of 3")).toBeInTheDocument();
    });
    expect(mocked.districtDetail).toHaveBeenCalledTimes(2);
    expect(screen.getByRole("status")).toHaveTextContent("Stationed a guard in Lantern Quarter.");
  });

  it("shows guard info without a station button on a rival district", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    mocked.districtDetail.mockResolvedValue(initialDetail());
    renderPage("harbor_row");
    const panel = await screen.findByRole("region", { name: "District guards" });
    expect(within(panel).getByText("0 of 3")).toBeInTheDocument();
    expect(
      within(panel).getByText("You can only station guards in a district your crew controls."),
    ).toBeInTheDocument();
    expect(within(panel).queryByRole("button", { name: /Station guard/ })).not.toBeInTheDocument();
  });

  it("offers a clear error and retry when the engine call fails", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    mocked.districtDetail.mockRejectedValueOnce(new Error("Unknown district: nowhere."));
    renderPage("nowhere");
    expect(await screen.findByText("Unknown district: nowhere.")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "We could not open this district" })).toBeInTheDocument();
    mocked.districtDetail.mockResolvedValue(initialDetail());
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("heading", { name: "Harbor Row", level: 1 })).toBeInTheDocument();
  });
});
