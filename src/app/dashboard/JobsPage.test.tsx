import { fireEvent, render, screen } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";

import * as ipc from "../../lib/ipc";
import type { JobOutcomeView, JobRunView } from "../../lib/ipc";
import { JobsPage } from "./JobsPage";
import { dashboardView, jobsReadyScreen, loadInfo } from "./testFixtures";

vi.mock("../../lib/ipc", () => ({
  jobs: vi.fn(),
  startJob: vi.fn(),
}));

const mocked = vi.mocked(ipc);

function renderPage() {
  return render(
    <MemoryRouter initialEntries={["/crimes"]}>
      <JobsPage />
    </MemoryRouter>,
  );
}

function outcome(overrides: Partial<JobOutcomeView> = {}): JobOutcomeView {
  return {
    crimeId: "pickpocket",
    title: "Pickpocket",
    districtName: "Lantern Quarter",
    success: true,
    arrested: false,
    result: "success",
    headline: "Job complete",
    detail: "Pickpocket paid $12.50. +10 XP, +5 heat. The money is in your wallet.",
    cashDeltaCents: 1_250,
    cashDeltaDisplay: "+$12.50",
    cashBeforeDisplay: "$25,000.00",
    cashAfterDisplay: "$25,012.50",
    rewardCents: 1_250,
    costCents: 0,
    ledgerTxId: "job-1-reward",
    ledgerMemo: "Job reward: Pickpocket",
    roll: 1_234,
    chanceBps: 7_500,
    heatAdded: 5,
    heatAfter: 5,
    energyCost: 2,
    energyAfter: 18,
    wantedLevelAfter: 0,
    xpGained: 10,
    xpAfter: 260,
    rankAfter: "Associate",
    rankUp: null,
    jailedUntilTick: null,
    jailDisplay: null,
    notificationTitle: "Job complete: Pickpocket",
    stateHash: "a".repeat(64),
    ...overrides,
  };
}

describe("JobsPage", () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it("shows the real catalogue with rules values and disables locked jobs", async () => {
    mocked.jobs.mockResolvedValue(jobsReadyScreen());
    renderPage();

    expect(await screen.findByRole("heading", { name: "Start a Job" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Crimes" })).toHaveAttribute("aria-current", "page");
    expect(screen.getByRole("button", { name: "Home" })).not.toHaveAttribute("aria-current");
    expect(screen.getByText("1 job is open to you. Each attempt rolls against the rules engine.")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Pickpocket" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Wire Transfer Scam" })).toBeInTheDocument();
    expect(screen.getAllByText("75% success").length).toBeGreaterThan(0);
    expect(screen.getAllByText("$5.00 – $25.00").length).toBeGreaterThan(0);
    expect(screen.getAllByText("5% arrest risk").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Rank: needs Runner (you are Associate)").length).toBeGreaterThan(0);
    expect(screen.getByText("No jobs tried yet. Every attempt is recorded here with its real result.")).toBeInTheDocument();

    const startButtons = screen.getAllByRole("button", { name: /Start job|Locked/ });
    const pickpocketStart = screen
      .getByRole("region", { name: "Job: Pickpocket" })
      .querySelector("button.btn-primary") as HTMLButtonElement;
    expect(pickpocketStart).toBeEnabled();
    const scamButton = screen.getByRole("button", { name: "Locked" });
    expect(scamButton).toBeDisabled();
    expect(startButtons.length).toBe(2);
  });

  it("starts a job through the engine and shows the real success outcome", async () => {
    mocked.jobs.mockResolvedValue(jobsReadyScreen());
    const run: JobRunView = {
      outcome: outcome(),
      dashboard: dashboardView(),
      load: loadInfo(),
      jobs: { ...jobsReadyScreen().jobs, recent: [] },
    };
    mocked.startJob.mockResolvedValue(run);
    renderPage();

    const card = await screen.findByRole("region", { name: "Job: Pickpocket" });
    fireEvent.click(screen.getByRole("button", { name: "Start job" }));

    expect(await screen.findByRole("heading", { name: "Job complete" })).toBeInTheDocument();
    expect(mocked.startJob).toHaveBeenCalledWith({ crimeId: "pickpocket", districtId: "lantern_quarter" });
    const panel = screen.getByRole("status", { name: "Job outcome" });
    expect(panel).toHaveTextContent("+$12.50");
    expect(panel).toHaveTextContent("job-1-reward");
    expect(panel).toHaveTextContent("Job reward: Pickpocket");
    expect(panel).toHaveTextContent("+5 → 5");
    expect(panel).toHaveTextContent("+10 → 260");
    expect(panel).toHaveTextContent("Job complete: Pickpocket");
    expect(card).toBeInTheDocument();
  });

  it("shows an arrest outcome and the jail notice from the engine", async () => {
    mocked.jobs.mockResolvedValue(jobsReadyScreen());
    const arrested = outcome({
      success: false,
      arrested: true,
      result: "arrested",
      headline: "Arrested",
      detail: "Pickpocket went wrong and the police arrested you. Heat +2. You are in jail for 1d 0h.",
      cashDeltaCents: 0,
      cashDeltaDisplay: "$0.00",
      cashAfterDisplay: "$25,000.00",
      rewardCents: 0,
      ledgerTxId: null,
      ledgerMemo: null,
      heatAdded: 2,
      heatAfter: 2,
      xpGained: 0,
      xpAfter: 250,
      jailedUntilTick: 29_966_581 + 1440,
      jailDisplay: "1d 0h",
      notificationTitle: "Arrested: Pickpocket",
    });
    mocked.startJob.mockResolvedValue({
      outcome: arrested,
      dashboard: dashboardView(),
      load: loadInfo(),
      jobs: {
        ...jobsReadyScreen().jobs,
        availableCount: 0,
        jailNotice: "You are in jail for 1d 0h. You cannot start a job until you are released.",
      },
    });
    renderPage();

    await screen.findByRole("heading", { name: "Pickpocket" });
    fireEvent.click(screen.getByRole("button", { name: "Start job" }));

    expect(await screen.findByRole("heading", { name: "Arrested" })).toBeInTheDocument();
    expect(screen.getByRole("status", { name: "Job outcome" })).toHaveTextContent("No money moved");
    expect(screen.getByRole("status", { name: "Job outcome" })).toHaveTextContent("In jail for 1d 0h");
    expect(
      screen.getByText("You are in jail for 1d 0h. You cannot start a job until you are released."),
    ).toBeInTheDocument();
  });

  it("shows the engine error in plain words when a job is rejected", async () => {
    mocked.jobs.mockResolvedValue(jobsReadyScreen());
    mocked.startJob.mockRejectedValue(new Error("Pickpocket is on cooldown. Ready in 30m."));
    renderPage();

    await screen.findByRole("heading", { name: "Pickpocket" });
    fireEvent.click(screen.getByRole("button", { name: "Start job" }));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Pickpocket is on cooldown. Ready in 30m.");
  });

  it("shows a plain error with retry when the job board cannot load", async () => {
    mocked.jobs.mockRejectedValueOnce(new Error("We could not open your world.")).mockResolvedValueOnce(jobsReadyScreen());
    renderPage();

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("We could not open your world.");
    fireEvent.click(screen.getByRole("button", { name: /try again/i }));
    expect(await screen.findByRole("heading", { name: "Pickpocket" })).toBeInTheDocument();
  });
});
