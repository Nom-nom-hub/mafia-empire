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
