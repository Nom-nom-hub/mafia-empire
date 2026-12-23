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
  hireGuard: vi.fn(),
  dismissGuard: vi.fn(),
  declareWar: vi.fn(),
  attackDistrict: vi.fn(),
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
    guardOfficers: [],
    guardRosterSummary: "No guard officers posted here.",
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
      guardOfficers: [],
      guardRosterSummary: "No guard officers posted here.",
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
      guardOfficers: [
        {
          id: "guard-1",
          name: "Marco Bellini",
          tier: 1,
          tierLabel: "Rookie",
          defenseBonus: 25,
          wageCents: 9_000,
          wageDisplay: "$90.00/day",
          hiredAtTick: 20_000_000,
          hiredTimeLabel: "just now",
        },
      ],
      guardRosterSummary: "1 guard officer posted: Marco Bellini (Rookie). Daily wages are paid from your wallet at each day boundary.",
    };
    mocked.dashboard.mockResolvedValue(readyState());
    mocked.districtDetail.mockResolvedValueOnce(lanternDetail).mockResolvedValueOnce(guardedDetail);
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
    expect(within(panel).getByText("No guard officers posted here.")).toBeInTheDocument();
    fireEvent.click(within(panel).getByRole("button", { name: /Rookie · \$500\.00/ }));

    await waitFor(() => {
      expect(mocked.hireGuard).toHaveBeenCalledWith({ districtId: "lantern_quarter", tier: 1 });
    });
    await waitFor(() => {
      expect(within(screen.getByRole("region", { name: "District guards" })).getByText("1 of 3")).toBeInTheDocument();
    });
    expect(within(screen.getByRole("region", { name: "District guards" })).getByText("Marco Bellini")).toBeInTheDocument();
    expect(screen.getByText(/1 guard officer posted: Marco Bellini/)).toBeInTheDocument();
    expect(mocked.districtDetail).toHaveBeenCalledTimes(2);
    expect(screen.getByRole("status")).toHaveTextContent("Hired Marco Bellini (Rookie) for Lantern Quarter");
  });

  it("declares war and then attacks a rival-held district from the War Room", async () => {
    const base = dashboardView();
    const harbor = initialDetail();
    const holder = (harbor.controllingRival ?? rivalsFixture()[0])!;
    const declaredRival = { ...holder, atWar: true, warState: "war", warStateLabel: "At war", canDeclareWar: false, nextAction: "At war: open a rival-held district to attack it." };
    const declaredDetail: DistrictDetailView = {
      ...harbor,
      controllingRival: declaredRival,
      rivals: harbor.rivals.map((rival) => (rival.id === holder.id ? declaredRival : rival)),
    };
    mocked.dashboard.mockResolvedValue(readyState());
    mocked.districtDetail
      .mockResolvedValueOnce(harbor)
      .mockResolvedValueOnce(declaredDetail)
      .mockResolvedValueOnce(declaredDetail);
    mocked.declareWar.mockResolvedValue({
      notice: {
        action: "declare_war",
        rivalId: holder.id,
        rivalName: holder.name,
        title: "War declared",
        message: "You declared war on Vesper Dockers. $5,000.00 paid.",
        costCents: 500_000,
        costDisplay: "$5,000.00",
        stateHash: "d".repeat(64),
      },
      dashboard: base,
    });
    mocked.attackDistrict.mockResolvedValue({
      notice: {
        action: "attack",
        districtId: "harbor_row",
        districtName: "Harbor Row",
        rivalId: holder.id,
        rivalName: holder.name,
        outcome: "repelled",
        outcomeLabel: "Repelled",
        title: "Attack Repelled",
        message: "Your crew attacked Harbor Row and was repelled. Cost: $2,500.00 paid.",
        reason: "Your crew attacked Harbor Row and was repelled. Attack 35 vs Defence 78.",
        attackScore: 35,
        defenseScore: 78,
        costCents: 250_000,
        costDisplay: "$2,500.00",
        stateHash: "e".repeat(64),
      },
      dashboard: base,
    });
    renderPage("harbor_row");

    const room = await screen.findByRole("region", { name: "War room" });
    expect(within(room).getByText(/Attack strength comes from your crew, home guards and business protection/)).toBeInTheDocument();
    fireEvent.click(within(room).getByRole("button", { name: "Declare war · $5,000.00" }));
    const declareDialog = screen.getByRole("dialog", { name: "Confirm declaring war" });
    expect(within(declareDialog).getByText(/Pay \$5,000\.00 from your wallet/)).toBeInTheDocument();
    expect(within(declareDialog).getByText(/becomes hostile and may counter-raid/)).toBeInTheDocument();
    fireEvent.click(within(declareDialog).getByRole("button", { name: "Declare war · $5,000.00" }));

    await waitFor(() => {
      expect(mocked.declareWar).toHaveBeenCalledWith({ rivalId: "ai-org-1" });
    });
    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Attack district · \$2,500\.00/ })).toBeInTheDocument();
    });
    fireEvent.click(screen.getByRole("button", { name: /Attack district · \$2,500\.00/ }));
    const attackDialog = screen.getByRole("dialog", { name: "Confirm attack" });
    expect(within(attackDialog).getByText(/Repelled: no change/)).toBeInTheDocument();
    fireEvent.click(within(attackDialog).getByRole("button", { name: "Attack · $2,500.00" }));
    await waitFor(() => {
      expect(mocked.attackDistrict).toHaveBeenCalledWith({ districtId: "harbor_row" });
    });
    expect(await screen.findByRole("status")).toHaveTextContent("Your crew attacked Harbor Row and was repelled.");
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
