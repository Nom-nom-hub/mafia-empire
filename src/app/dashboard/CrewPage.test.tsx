import { fireEvent, render, screen, within } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";

import * as ipc from "../../lib/ipc";
import type { CrewActionResult } from "../../lib/ipc";
import { CrewPage } from "./CrewPage";
import { crewReadyScreen } from "./testFixtures";

vi.mock("../../lib/ipc", () => ({
  crew: vi.fn(),
  trainSkill: vi.fn(),
  hireHelper: vi.fn(),
  trainHelper: vi.fn(),
  assignHelper: vi.fn(),
  dismissHelper: vi.fn(),
}));

const mocked = vi.mocked(ipc);

function renderPage() {
  return render(
    <MemoryRouter initialEntries={["/crew"]}>
      <CrewPage />
    </MemoryRouter>,
  );
}

function actionResult(
  notice: CrewActionResult["notice"],
  overrides: Partial<Extract<ipc.CrewScreen, { kind: "ready" }>["crew"]> = {},
): CrewActionResult {
  const base = crewReadyScreen();
  return {
    notice,
    screen: { ...base, crew: { ...base.crew, ...overrides } },
  };
}

describe("CrewPage", () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it("shows real skills, helper roster, recruit options and job assignments", async () => {
    mocked.crew.mockResolvedValue(crewReadyScreen());
    renderPage();

    expect(await screen.findByRole("heading", { name: "Crew & Skills" })).toBeInTheDocument();
    const nav = screen.getByRole("navigation", { name: "Main" });
    expect(within(nav).getByRole("button", { name: "Crew" })).toHaveAttribute("aria-current", "page");

    // Skills with rank pips, bonus text and train buttons.
    expect(screen.getByRole("heading", { name: "Intimidation" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Lockpicking" })).toBeInTheDocument();
    expect(screen.getByText("Used by Dock Shakedown")).toBeInTheDocument();
    expect(screen.getAllByText("$250.00 for rank 1").length).toBe(2);
    expect(screen.getAllByRole("button", { name: "Train to rank 1" })).toHaveLength(2);
    expect(screen.getAllByText("+2.5% per rank on jobs that use it").length).toBe(2);
    expect(screen.getAllByLabelText("Rank 0 of 5").length).toBe(2);

    // Helper roster with training progress and assignment.
    expect(screen.getByRole("heading", { name: "Nico Falco" })).toBeInTheDocument();
    expect(screen.getByText("Next rank in 4h 0m (120/360)")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Train to rank 2" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Assign to Dock Shakedown" })).toBeEnabled();
    expect(screen.getByText("Needs 1 · 0 of 3 slots filled")).toBeInTheDocument();

    // Recruit options with hire buttons.
    expect(screen.getAllByRole("button", { name: "Hire Muscle" })[0]).toBeEnabled();
    expect(screen.getAllByRole("button", { name: "Hire Lookout" })[0]).toBeEnabled();

    // Daily wages are shown on the overview tile, helper card and recruit cards.
    expect(screen.getByText("Daily wages")).toBeInTheDocument();
    expect(screen.getAllByText("$60.00/day").length).toBeGreaterThan(0);
    expect(screen.getByText("$60.00/day wage")).toBeInTheDocument();
    expect(screen.getByText("$45.00/day wage")).toBeInTheDocument();
    expect(document.body).toHaveTextContent("Daily wage $60.00/day — charged from your wallet at each day boundary.");
    expect(screen.getByRole("button", { name: "Dismiss" })).toBeEnabled();
  });

  it("trains a skill through the engine and shows the ledger posting", async () => {
    mocked.crew.mockResolvedValue(crewReadyScreen());
    mocked.trainSkill.mockResolvedValue(
      actionResult({
        action: "skill",
        title: "Intimidation rank 1",
        message: "Intimidation is now rank 1 of 5. Paid $250.00. Each rank adds 2.5% success on jobs that use it.",
        amountDisplay: "$250.00",
        ledgerTxId: "skill-intimidation-1",
        ledgerMemo: "Skill training: Intimidation rank 1",
        stateHash: "a".repeat(64),
      }),
    );
    renderPage();

    const trainButtons = await screen.findAllByRole("button", { name: "Train to rank 1" });
    fireEvent.click(trainButtons[0]!);

    expect(await screen.findByText("Intimidation rank 1")).toBeInTheDocument();
    expect(mocked.trainSkill).toHaveBeenCalledWith({ skillId: "intimidation" });
    const panel = screen.getByRole("status", { name: "Crew action result" });
    expect(panel).toHaveTextContent("Ledger entry skill-intimidation-1");
    expect(panel).toHaveTextContent("Skill training: Intimidation rank 1");
  });

  it("hires a helper and assigns them to a job through the engine", async () => {
    mocked.crew.mockResolvedValue(crewReadyScreen());
    mocked.hireHelper.mockResolvedValue(
      actionResult(
        {
          action: "hire",
          title: "Hired Rosa Bianchi",
          message: "Rosa Bianchi joined as Muscle for $1,500.00.",
          amountDisplay: "$1,500.00",
          ledgerTxId: "hire-helper-2",
          ledgerMemo: "Hire helper: Rosa Bianchi",
          stateHash: "b".repeat(64),
        },
        { helperCount: 2, summary: "2 helpers · 0 assigned to a job." },
      ),
    );
    mocked.assignHelper.mockResolvedValue(
      actionResult(
        {
          action: "assign",
          title: "Nico Falco assigned",
          message: "Nico Falco is assigned to Dock Shakedown. 1 of 3 helper slots filled (job needs 1).",
          amountDisplay: null,
          ledgerTxId: null,
          ledgerMemo: null,
          stateHash: "c".repeat(64),
        },
        { assignedCount: 1, summary: "1 helper · 1 assigned to a job." },
      ),
    );
    renderPage();

    const hireButtons = await screen.findAllByRole("button", { name: "Hire Muscle" });
    fireEvent.click(hireButtons[0]!);
    expect(mocked.hireHelper).toHaveBeenCalledWith({ helperDefId: "muscle" });
    expect(await screen.findByText("Hired Rosa Bianchi")).toBeInTheDocument();
    expect(screen.getByRole("status", { name: "Crew action result" })).toHaveTextContent(
      "Ledger entry hire-helper-2",
    );

    fireEvent.click(screen.getByRole("button", { name: "Assign to Dock Shakedown" }));
    expect(mocked.assignHelper).toHaveBeenCalledWith({
      helperId: "helper-1",
      crimeId: "dock_shakedown",
    });
  });

  it("dismisses a helper with a confirm step and shows the notice", async () => {
    mocked.crew.mockResolvedValue(crewReadyScreen());
    mocked.dismissHelper.mockResolvedValue(
      actionResult(
        {
          action: "dismiss",
          title: "Dismissed Nico Falco",
          message: "Nico Falco (Muscle) left the crew. The $60.00/day wage stops.",
          amountDisplay: null,
          ledgerTxId: null,
          ledgerMemo: null,
          stateHash: "d".repeat(64),
        },
        {
          helpers: [],
          helperCount: 0,
          assignedCount: 0,
          dailyWagesCents: 0,
          dailyWagesDisplay: "$0.00/day",
          summary: "No helpers · 0 assigned to a job.",
        },
      ),
    );
    renderPage();

    fireEvent.click(await screen.findByRole("button", { name: "Dismiss" }));
    expect(mocked.dismissHelper).not.toHaveBeenCalled();
    expect(screen.getByText("Dismiss Nico Falco?")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Confirm dismiss" }));
    expect(mocked.dismissHelper).toHaveBeenCalledWith({ helperId: "helper-1" });
    expect(await screen.findByText("Dismissed Nico Falco")).toBeInTheDocument();
    const panel = screen.getByRole("status", { name: "Crew action result" });
    expect(panel).toHaveTextContent("The $60.00/day wage stops.");
    expect(await screen.findByText("You have no helpers yet.")).toBeInTheDocument();
  });

  it("shows the engine error in plain words when an action is rejected", async () => {
    mocked.crew.mockResolvedValue(crewReadyScreen());
    mocked.hireHelper.mockRejectedValue(
      new Error("Hiring a Muscle costs $1,500.00. You have $900.00. Collect income or do jobs first."),
    );
    renderPage();

    const hireButtons = await screen.findAllByRole("button", { name: "Hire Muscle" });
    fireEvent.click(hireButtons[0]!);

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("You have $900.00. Collect income or do jobs first.");
  });

  it("shows a plain error with retry when the screen cannot load", async () => {
    mocked.crew
      .mockRejectedValueOnce(new Error("We could not open your world."))
      .mockResolvedValueOnce(crewReadyScreen());
    renderPage();

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("We could not open your world.");
    fireEvent.click(screen.getByRole("button", { name: /try again/i }));
    expect(await screen.findByRole("heading", { name: "Intimidation" })).toBeInTheDocument();
  });
});
