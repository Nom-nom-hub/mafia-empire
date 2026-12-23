import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";

import * as ipc from "../../lib/ipc";
import type { DashboardView, InvestigationView, PoliceActionResult, PoliceView } from "../../lib/ipc";
import { PolicePage } from "./PolicePage";
import { dashboardView, readyState } from "./testFixtures";

vi.mock("../../lib/ipc", () => ({
  dashboard: vi.fn(),
  bribeOfficial: vi.fn(),
  layLow: vi.fn(),
  hireLawyer: vi.fn(),
  jailLawyer: vi.fn(),
  payFixer: vi.fn(),
  orderCrew: vi.fn(),
  serveJailDay: vi.fn(),
}));

const mocked = vi.mocked(ipc);

function renderPage() {
  return render(
    <MemoryRouter initialEntries={["/police"]}>
      <PolicePage />
    </MemoryRouter>,
  );
}

function investigation(overrides: Partial<InvestigationView> = {}): InvestigationView {
  return {
    id: "inv-lantern-1",
    districtId: "lantern_quarter",
    districtName: "Lantern Quarter",
    stage: "patrols",
    stageLabel: "Patrols",
    stageIndex: 0,
    stages: ["Patrols", "Warrants", "Raid Squad"],
    stageEndsTick: 29_970_901,
    countdownLabel: "1d 4h",
    stageEndsDayLabel: "Day 20,002",
    startedTimeLabel: "just now",
    heat: 320,
    heatLabel: "Hot · 320",
    officialId: "patrol_captain",
    officialName: "Mara Voss",
    officialTitle: "Patrol Captain",
    wantedLevel: 1,
    bribeCostCents: 330_000,
    bribeCostDisplay: "$3,300.00",
    canBribe: true,
    bribeBlockReason: null,
    bribeCooldownDaysLeft: 0,
    nextAction: "Bribe Patrol Captain Mara Voss for $3,300.00, lay low for 3 days, or let it run.",
    story: "Patrol Captain patrols are watching Lantern Quarter after heat reached 320.",
    ...overrides,
  };
}

function policeWith(overrides: Partial<PoliceView> = {}): PoliceView {
  return { ...dashboardView().police, ...overrides };
}

function dashboardWith(police: Partial<PoliceView>): DashboardView {
  const base = dashboardView();
  const view = policeWith(police);
  return dashboardView({
    police: view,
    territory: {
      ...base.territory,
      districts: base.territory.districts.map((district) => {
        const heat = view.districts.find((entry) => entry.districtId === district.id);
        return heat
          ? { ...district, heat: heat.heat, heatLevel: heat.level, heatLabel: heat.heatLabel }
          : district;
      }),
    },
  });
}

function resultWith(view: DashboardView, message: string): PoliceActionResult {
  return {
    notice: {
      action: "test",
      title: "Done",
      message,
      districtId: null,
      costCents: 0,
      costDisplay: "$0.00",
      cooldownDaysLeft: 0,
      stateHash: "a".repeat(64),
    },
    dashboard: view,
  };
}

describe("PolicePage", () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it("shows heat per district, wanted level and the next action", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    renderPage();

    expect(await screen.findByRole("heading", { name: "Police" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Police" })).toHaveAttribute("aria-current", "page");
    const standing = screen.getByRole("region", { name: "Police standing" });
    expect(within(standing).getByText("Clean")).toBeInTheDocument();
    expect(within(standing).getByText("0 · Unknown")).toBeInTheDocument();
    expect(within(standing).getByText("Associate")).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Next action" })).toHaveTextContent(
      "No investigation is active. Keep heat low and collect income.",
    );
    const heat = screen.getByRole("region", { name: "District heat" });
    expect(within(heat).getByRole("listitem", { name: "District heat: Lantern Quarter" })).toHaveTextContent(
      "Watched · 170",
    );
    expect(within(heat).getByRole("listitem", { name: "District heat: Harbor Row" })).toHaveTextContent(
      "Quiet · 40",
    );
    expect(within(heat).queryByText(/\.\d/)).not.toBeInTheDocument();
  });

  it("shows a live investigation with stages and confirms a bribe", async () => {
    const inv = investigation();
    mocked.dashboard.mockResolvedValue(
      readyState(
        dashboardWith({
          nextAction: "Lantern Quarter: Bribe Patrol Captain Mara Voss for $3,300.00.",
          investigations: [inv],
        }),
      ),
    );
    const after = dashboardWith({
      investigations: [],
      bribeCooldownDaysLeft: 5,
      log: [
        {
          atTick: 29_967_000,
          timeLabel: "just now",
          dayLabel: "Day 20,001",
          districtId: "lantern_quarter",
          districtName: "Lantern Quarter",
          kind: "bribe",
          kindLabel: "Bribe",
          title: "Bribe accepted",
          message: "Paid $3,300.00 to Patrol Captain Mara Voss.",
          outcome: "bribe",
          outcomeLabel: "Bribe accepted",
          costCents: 330_000,
          costDisplay: "$3,300.00 paid",
        },
      ],
    });
    mocked.bribeOfficial.mockResolvedValue(resultWith(after, "Paid $3,300.00 to Patrol Captain Mara Voss."));
    renderPage();

    const card = await screen.findByRole("listitem", { name: "Investigation: Lantern Quarter" });
    expect(within(card).getByText("1. Patrols")).toBeInTheDocument();
    expect(within(card).getByText("2. Warrants")).toBeInTheDocument();
    expect(within(card).getByText("3. Raid Squad")).toBeInTheDocument();
    expect(within(card).getByText("1d 4h left")).toBeInTheDocument();
    expect(within(card).getByText("Patrol Captain Mara Voss")).toBeInTheDocument();
    expect(within(card).getByText("$3,300.00")).toBeInTheDocument();

    fireEvent.click(within(card).getByRole("button", { name: "Bribe official · $3,300.00" }));
    const dialog = screen.getByRole("dialog", { name: "Confirm Bribe Patrol Captain Mara Voss?" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Bribe · $3,300.00" }));

    await waitFor(() => {
      expect(mocked.bribeOfficial).toHaveBeenCalledWith({ districtId: "lantern_quarter" });
    });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: "Confirm Bribe Patrol Captain Mara Voss?" })).not.toBeInTheDocument();
    });
    expect(screen.getByRole("status")).toHaveTextContent("Paid $3,300.00 to Patrol Captain Mara Voss.");
    expect(screen.getByRole("region", { name: "Police log" })).toHaveTextContent("Bribe accepted");
  });

  it("shows jail with release day and confirms a fixer", async () => {
    const jailed = dashboardWith({
      jailed: true,
      releaseTick: 29_970_901,
      releaseDayLabel: "Day 20,003",
      jailRemainingDays: 2,
      jailRemainingDisplay: "1d 12h",
      nextAction: "You are in jail. Work the case down with a lawyer, pay a fixer, order your crew or serve your time.",
      canJailLawyer: true,
      canPayFixer: true,
      canOrderCrew: true,
      canServeTime: true,
      fixerCostCents: 450_000,
      fixerCostDisplay: "$4,500.00",
      jailLawyerCostCents: 270_000,
      jailLawyerCostDisplay: "$2,700.00",
      layLowBlockReason: "You are in jail. Use the jail actions until you are released.",
      canLayLow: false,
      hireLawyerBlockReason: "You are in jail. Use the jail lawyer action instead.",
      canHireLawyer: false,
    });
    mocked.dashboard.mockResolvedValue(readyState(jailed));
    const released = dashboardWith({
      ...jailed.police,
      jailed: false,
      releaseTick: null,
      releaseDayLabel: null,
      jailRemainingDays: 0,
      jailRemainingDisplay: null,
      canJailLawyer: false,
      canPayFixer: false,
      canOrderCrew: false,
      canServeTime: false,
      fixerBlockReason: "You are not in jail.",
      nextAction: "No investigation is active. Keep heat low and collect income.",
    });
    mocked.payFixer.mockResolvedValue(resultWith(released, "Paid $4,500.00 to a fixer. You are free."));
    renderPage();

    const jail = await screen.findByRole("region", { name: "Jail" });
    expect(within(jail).getByText(/Release Day 20,003/)).toBeInTheDocument();
    expect(within(jail).getByText("2d left")).toBeInTheDocument();
    expect(within(jail).getByRole("button", { name: "Lawyer · $2,700.00" })).toBeEnabled();
    expect(within(jail).getByRole("button", { name: "Order crew · $500.00" })).toBeEnabled();
    expect(within(jail).getByRole("button", { name: "Serve one day in jail" })).toBeEnabled();
    fireEvent.click(within(jail).getByRole("button", { name: "Fixer · $4,500.00" }));
    const dialog = screen.getByRole("dialog", { name: "Confirm Pay a fixer for early release?" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Pay fixer · $4,500.00" }));

    await waitFor(() => {
      expect(mocked.payFixer).toHaveBeenCalledWith({});
    });
    await waitFor(() => {
      expect(screen.queryByRole("region", { name: "Jail" })).not.toBeInTheDocument();
    });
    expect(screen.getByRole("status")).toHaveTextContent("Paid $4,500.00 to a fixer. You are free.");
  });

  it("confirms lay low and hire lawyer, and shows refusals from the engine", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    mocked.layLow.mockRejectedValue(new Error("You laid low recently. You can lay low again in 2 days."));
    renderPage();

    const legal = await screen.findByRole("region", { name: "Legal and cover" });
    fireEvent.click(within(legal).getByRole("button", { name: "Lay low for 3 days" }));
    const dialog = screen.getByRole("dialog", { name: "Confirm Lay low for 3 days?" });
    expect(within(dialog).getByText(/Crimes, war declarations and attacks are blocked/)).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: "Lay low for 3 days" }));

    await waitFor(() => {
      expect(mocked.layLow).toHaveBeenCalledWith({});
    });
    expect(await within(dialog).findByRole("alert")).toHaveTextContent(
      "You laid low recently. You can lay low again in 2 days.",
    );
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog", { name: "Confirm Lay low for 3 days?" })).not.toBeInTheDocument();
    expect(within(legal).getByRole("button", { name: "Retain lawyer · $2,400.00" })).toBeEnabled();
  });
});
