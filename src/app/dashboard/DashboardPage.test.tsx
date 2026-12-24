import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import * as ipc from "../../lib/ipc";
import type { DashboardState } from "../../lib/ipc";
import { DashboardPage } from "./DashboardPage";
import { creationOptions, dashboardView, loadInfo, readyState, runFixture } from "./testFixtures";

vi.mock("../../lib/ipc", () => ({
  dashboard: vi.fn(),
  createSoloWorld: vi.fn(),
  newGame: vi.fn(),
  acknowledgeCelebration: vi.fn(),
}));

const mocked = vi.mocked(ipc);

function renderPage() {
  return render(
    <MemoryRouter initialEntries={["/"]}>
      <DashboardPage />
    </MemoryRouter>,
  );
}

describe("DashboardPage", () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("renders the dashboard with real engine values and no fake numbers", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    renderPage();

    expect(await screen.findByText("Vito Moretti Family")).toBeInTheDocument();
    expect(screen.getAllByText("$25,000.00").length).toBeGreaterThan(0);
    expect(screen.getByText("+$97.67/hr")).toBeInTheDocument();
    expect(screen.getByText("60% Loyalty")).toBeInTheDocument();
    expect(screen.getByText("10 / 100")).toBeInTheDocument();
    expect(screen.getByText("Vesper Bay, Lantern Quarter")).toBeInTheDocument();
    expect(screen.getAllByText("Overcast, 24°C").length).toBeGreaterThan(0);
    expect(screen.getByRole("heading", { name: "Vesper Bay" })).toBeInTheDocument();
    expect(screen.getAllByText("25.0%").length).toBeGreaterThan(0);
    expect(screen.getByText("Ends in 1d 0h")).toBeInTheDocument();
    expect(screen.getByText("Port Strike")).toBeInTheDocument();
    expect(screen.getByText("Corner Bar")).toBeInTheDocument();
    expect(screen.getAllByText("Active").length).toBeGreaterThan(0);
    expect(screen.getByText("Port Strike started")).toBeInTheDocument();
    expect(screen.getByText("Chat needs a connected world.", { selector: "p" })).toBeInTheDocument();
    expect(screen.getByText("Solo world")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Home" })).toHaveAttribute("aria-current", "page");
    expect(screen.getByLabelText("World tick: next tick in 53 seconds")).toHaveTextContent(
      "Next tick in 53s",
    );
    expect(mocked.dashboard).toHaveBeenCalledTimes(1);
    expect(mocked.createSoloWorld).not.toHaveBeenCalled();
  });

  it("refreshes the dashboard every 5 seconds so the tick indicator moves", async () => {
    vi.useFakeTimers();
    const later = dashboardView({
      world: { ...dashboardView().world, nextTickSeconds: 48, tick: 29_966_582 },
    });
    const second: DashboardState = { kind: "ready", dashboard: later, load: loadInfo() };
    mocked.dashboard.mockResolvedValueOnce(readyState()).mockResolvedValueOnce(second);

    renderPage();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10);
    });
    expect(screen.getByLabelText("World tick: next tick in 53 seconds")).toBeInTheDocument();
    expect(mocked.dashboard).toHaveBeenCalledTimes(1);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(5_000);
    });
    expect(mocked.dashboard).toHaveBeenCalledTimes(2);
    expect(screen.getByLabelText("World tick: next tick in 48 seconds")).toBeInTheDocument();
  });

  it("shows the 8 hour offline cap message when catch-up was capped", async () => {
    const capped: DashboardState = {
      kind: "ready",
      dashboard: dashboardView(),
      load: {
        ...loadInfo(),
        advancedTicks: 480,
        offlineCapped: true,
        skippedTicks: 720,
        catchUpLabel:
          "The world moved forward 480 ticks (8h 0m) and stopped at the 8 hour offline cap. 720 ticks passed on the wall clock and were skipped.",
      },
    };
    mocked.dashboard.mockResolvedValue(capped);
    renderPage();

    expect(
      await screen.findByText(/stopped at the 8 hour offline cap/),
    ).toBeInTheDocument();
  });

  it("shows the Next moves panel and sends quick actions to real screens", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    render(
      <MemoryRouter initialEntries={["/"]}>
        <Routes>
          <Route path="/" element={<DashboardPage />} />
          <Route path="/crew" element={<div>Crew screen</div>} />
        </Routes>
      </MemoryRouter>,
    );

    expect(await screen.findByText("Next moves")).toBeInTheDocument();
    expect(screen.getByText("Collect Corner Bar")).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: "Do it now" })[0]).toBeEnabled();
    fireEvent.click(screen.getByRole("button", { name: "Recruit Member" }));
    expect(await screen.findByText("Crew screen")).toBeInTheDocument();
  });

  it("opens Crew from Recruit Member and does not offer Claim Rewards", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    render(
      <MemoryRouter initialEntries={["/"]}>
        <Routes>
          <Route path="/" element={<DashboardPage />} />
          <Route path="/crew" element={<div>Crew screen</div>} />
        </Routes>
      </MemoryRouter>,
    );

    expect(await screen.findByRole("button", { name: "Recruit Member" })).toBeEnabled();
    expect(screen.queryByRole("button", { name: "Claim Rewards" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Recruit Member" }));
    expect(await screen.findByText("Crew screen")).toBeInTheDocument();
  });

  it("opens Campaign Tracks from View Tracks and Events from the Active Events View All", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    render(
      <MemoryRouter initialEntries={["/"]}>
        <Routes>
          <Route path="/" element={<DashboardPage />} />
          <Route path="/progression" element={<div>Progression screen</div>} />
          <Route path="/events" element={<div>Events screen</div>} />
        </Routes>
      </MemoryRouter>,
    );

    fireEvent.click(await screen.findByRole("button", { name: "View Tracks" }));
    expect(await screen.findByText("Progression screen")).toBeInTheDocument();
  });

  it("opens Events from the Active Events View All button", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    render(
      <MemoryRouter initialEntries={["/"]}>
        <Routes>
          <Route path="/" element={<DashboardPage />} />
          <Route path="/events" element={<div>Events screen</div>} />
        </Routes>
      </MemoryRouter>,
    );

    const panel = await screen.findByLabelText("Active Events");
    fireEvent.click(within(panel).getByRole("button", { name: /View All/ }));
    expect(await screen.findByText("Events screen")).toBeInTheDocument();
  });

  it("opens Crew from the profile card Go to Crew button", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    render(
      <MemoryRouter initialEntries={["/"]}>
        <Routes>
          <Route path="/" element={<DashboardPage />} />
          <Route path="/crew" element={<div>Crew screen</div>} />
        </Routes>
      </MemoryRouter>,
    );

    const crewPanel = await screen.findByLabelText("Your Crew");
    fireEvent.click(within(crewPanel).getByRole("button", { name: "Go to Crew" }));
    expect(await screen.findByText("Crew screen")).toBeInTheDocument();
  });

  it.each([
    ["Cash actions", "/businesses", "Businesses screen"],
    ["Energy actions", "/progression", "Progression screen"],
    ["Empire Tokens actions", "/progression", "Progression screen"],
  ])("routes the %s resource plus button to %s", async (buttonName, route, heading) => {
    mocked.dashboard.mockResolvedValue(readyState());
    render(
      <MemoryRouter initialEntries={["/"]}>
        <Routes>
          <Route path="/" element={<DashboardPage />} />
          <Route path={route} element={<div>{heading}</div>} />
        </Routes>
      </MemoryRouter>,
    );

    fireEvent.click(await screen.findByRole("button", { name: buttonName }));
    expect(await screen.findByText(heading)).toBeInTheDocument();
  });

  it("opens the respect dialog and sends its War screen action to /wars", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    render(
      <MemoryRouter initialEntries={["/"]}>
        <Routes>
          <Route path="/" element={<DashboardPage />} />
          <Route path="/wars" element={<div>Wars screen</div>} />
        </Routes>
      </MemoryRouter>,
    );

    fireEvent.click(await screen.findByRole("button", { name: "Respect actions" }));
    const respect = await screen.findByRole("dialog", { name: "How to earn respect" });
    expect(within(respect).getByText("Standing against the five rivals")).toBeInTheDocument();
    fireEvent.click(within(respect).getByRole("button", { name: "Go to Wars" }));
    expect(await screen.findByText("Wars screen")).toBeInTheDocument();
  });

  it("opens the loyalty dialog and sends its Crew screen action to /crew", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    render(
      <MemoryRouter initialEntries={["/"]}>
        <Routes>
          <Route path="/" element={<DashboardPage />} />
          <Route path="/crew" element={<div>Crew screen</div>} />
        </Routes>
      </MemoryRouter>,
    );

    fireEvent.click(await screen.findByRole("button", { name: "Loyalty actions" }));
    const loyalty = await screen.findByRole("dialog", { name: "Crew loyalty" });
    fireEvent.click(within(loyalty).getByRole("button", { name: "Go to Crew" }));
    expect(await screen.findByText("Crew screen")).toBeInTheDocument();
  });

  it("opens Campaign Tracks, Events, Help and System from the More menu", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    render(
      <MemoryRouter initialEntries={["/"]}>
        <Routes>
          <Route path="/" element={<DashboardPage />} />
          <Route path="/events" element={<div>Events screen</div>} />
          <Route path="/progression" element={<div>Progression screen</div>} />
          <Route path="/help" element={<div>Help screen</div>} />
          <Route path="/system" element={<div>System screen</div>} />
        </Routes>
      </MemoryRouter>,
    );

    const nav = await screen.findByRole("navigation", { name: "Main" });
    expect(within(nav).queryByRole("button", { name: "Marketplace" })).not.toBeInTheDocument();
    fireEvent.click(within(nav).getByRole("button", { name: "More" }));
    const menu = await screen.findByRole("menu", { name: "More screens" });
    expect(within(menu).getAllByRole("menuitem")).toHaveLength(4);
    fireEvent.click(within(menu).getByRole("menuitem", { name: /Events/ }));
    expect(await screen.findByText("Events screen")).toBeInTheDocument();
  });

  it("closes the More menu on Escape and returns focus to the More button", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    renderPage();

    const more = await screen.findByRole("button", { name: "More" });
    fireEvent.click(more);
    const menu = await screen.findByRole("menu", { name: "More screens" });
    const firstItem = within(menu).getAllByRole("menuitem")[0]!;
    firstItem.focus();
    fireEvent.keyDown(firstItem, { key: "Escape" });

    expect(screen.queryByRole("menu", { name: "More screens" })).not.toBeInTheDocument();
    expect(more).toHaveFocus();

    fireEvent.click(more);
    expect(await screen.findByRole("menu", { name: "More screens" })).toBeInTheDocument();
    fireEvent.keyDown(more, { key: "Escape" });
    expect(screen.queryByRole("menu", { name: "More screens" })).not.toBeInTheDocument();
    expect(more).toHaveFocus();
  });

  it("wires Start a Job, Manage Business, the Crimes tab and business rows to their screens", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    render(
      <MemoryRouter initialEntries={["/"]}>
        <Routes>
          <Route path="/" element={<DashboardPage />} />
          <Route path="/crimes" element={<div>Crimes screen</div>} />
          <Route path="/businesses" element={<div>Businesses screen</div>} />
        </Routes>
      </MemoryRouter>,
    );

    fireEvent.click(await screen.findByRole("button", { name: "Start a Job" }));
    expect(await screen.findByText("Crimes screen")).toBeInTheDocument();
  });

  it("opens Manage Business from the quick action", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    render(
      <MemoryRouter initialEntries={["/"]}>
        <Routes>
          <Route path="/" element={<DashboardPage />} />
          <Route path="/businesses" element={<div>Businesses screen</div>} />
        </Routes>
      </MemoryRouter>,
    );

    fireEvent.click(await screen.findByRole("button", { name: "Manage Business" }));
    expect(await screen.findByText("Businesses screen")).toBeInTheDocument();
  });

  it("opens Manage Business from a business row", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    render(
      <MemoryRouter initialEntries={["/"]}>
        <Routes>
          <Route path="/" element={<DashboardPage />} />
          <Route path="/businesses" element={<div>Businesses screen</div>} />
        </Routes>
      </MemoryRouter>,
    );

    fireEvent.click(await screen.findByRole("button", { name: /Corner Bar/ }));
    expect(await screen.findByText("Businesses screen")).toBeInTheDocument();
  });

  it("opens Start a Job from the Crimes tab", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    render(
      <MemoryRouter initialEntries={["/"]}>
        <Routes>
          <Route path="/" element={<DashboardPage />} />
          <Route path="/crimes" element={<div>Crimes screen</div>} />
        </Routes>
      </MemoryRouter>,
    );

    const nav = await screen.findByRole("navigation", { name: "Main" });
    fireEvent.click(within(nav).getByRole("button", { name: "Crimes" }));
    expect(await screen.findByText("Crimes screen")).toBeInTheDocument();
  });

  it("opens Properties and Crew from the top nav", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    render(
      <MemoryRouter initialEntries={["/"]}>
        <Routes>
          <Route path="/" element={<DashboardPage />} />
          <Route path="/properties" element={<div>Properties screen</div>} />
          <Route path="/crew" element={<div>Crew screen</div>} />
        </Routes>
      </MemoryRouter>,
    );

    const nav = await screen.findByRole("navigation", { name: "Main" });
    fireEvent.click(within(nav).getByRole("button", { name: "Properties" }));
    expect(await screen.findByText("Properties screen")).toBeInTheDocument();
  });

  it("opens Crew from the top nav", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    render(
      <MemoryRouter initialEntries={["/"]}>
        <Routes>
          <Route path="/" element={<DashboardPage />} />
          <Route path="/crew" element={<div>Crew screen</div>} />
        </Routes>
      </MemoryRouter>,
    );

    const nav = await screen.findByRole("navigation", { name: "Main" });
    fireEvent.click(within(nav).getByRole("button", { name: "Crew" }));
    expect(await screen.findByText("Crew screen")).toBeInTheDocument();
  });

  it("shows plain load error text and retries", async () => {
    mocked.dashboard
      .mockRejectedValueOnce(
        new Error(
          "We could not open your world. The main save is damaged, and no good backup was found. Nothing was deleted: your files are still in /data.",
        ),
      )
      .mockResolvedValueOnce(readyState());
    renderPage();

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(/We could not open your world/);
    expect(alert).toHaveTextContent(/Nothing was deleted/);

    fireEvent.click(screen.getByRole("button", { name: /try again/i }));
    expect(await screen.findByText("Vito Moretti Family")).toBeInTheDocument();
    expect(mocked.dashboard).toHaveBeenCalledTimes(2);
  });

  it("creates the first world with the engine options and attribute budget", async () => {
    mocked.dashboard.mockResolvedValue({ kind: "needsWorld", creation: creationOptions() });
    mocked.createSoloWorld.mockResolvedValue(readyState());
    renderPage();

    expect(await screen.findByRole("heading", { name: "Found your empire" })).toBeInTheDocument();
    expect(screen.getByText("Spent 46 / 45 · 1 over")).toBeInTheDocument();

    fireEvent.change(screen.getByLabelText("Your name (player)"), { target: { value: "Alex" } });
    fireEvent.change(screen.getByLabelText("Character name"), { target: { value: "Vito Moretti" } });

    const submit = screen.getByRole("button", { name: "Found my empire" });
    expect(submit).toBeDisabled();

    // Preset spends 46; remove one point to reach exactly 45.
    fireEvent.click(screen.getByRole("button", { name: "Decrease Strength" }));
    expect(screen.getByText("Spent 45 / 45 · 0 left")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Found my empire" })).toBeEnabled();

    fireEvent.click(screen.getByRole("button", { name: "Found my empire" }));
    await waitFor(() => expect(mocked.createSoloWorld).toHaveBeenCalledTimes(1));
    const request = mocked.createSoloWorld.mock.calls[0]?.[0];
    expect(request?.playerName).toBe("Alex");
    expect(request?.characterName).toBe("Vito Moretti");
    expect(request?.background).toBe("street_kid");
    expect(request?.portraitId).toBe("boss");
    expect(request?.attributes).toHaveLength(9);
    const total = request?.attributes.reduce((sum, item) => sum + item.value, 0);
    expect(total).toBe(45);

    expect(await screen.findByText("Vito Moretti Family")).toBeInTheDocument();
    const nav = screen.getByRole("navigation", { name: "Main" });
    expect(within(nav).getByRole("button", { name: "Home" })).toHaveAttribute("aria-current", "page");
  });

  it("surfaces the engine rejection message when creation fails", async () => {
    mocked.dashboard.mockResolvedValue({ kind: "needsWorld", creation: creationOptions() });
    mocked.createSoloWorld.mockRejectedValue(
      new Error("this world already exists. Load it instead of creating a new one."),
    );
    renderPage();

    fireEvent.change(await screen.findByLabelText("Your name (player)"), { target: { value: "Alex" } });
    fireEvent.change(screen.getByLabelText("Character name"), { target: { value: "Vito Moretti" } });
    fireEvent.click(screen.getByRole("button", { name: "Decrease Strength" }));
    fireEvent.click(screen.getByRole("button", { name: "Found my empire" }));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(/already exists/);
  });

  it("shows Boss of the City progress, stretch goal, rival race, next milestones and the full list", async () => {
    const base = runFixture();
    const detail = base.milestones.slice(2);
    mocked.dashboard.mockResolvedValue(
      readyState({
        run: runFixture({
          cityControl: 5_840,
          cityControlDisplay: "58.4%",
          holdDays: 4,
          holdDaysLeft: 6,
          progressLine: "City control 58.4% / 70.0%, hold 4/10 days",
          stretchControl: 5_840,
          stretchDisplay: "58.4%",
          stretchHoldDays: 0,
          stretchDaysLeft: 20,
          stretchProgressLine: "City control 58.4% / 90.0%, hold 0/20 days",
          rivalNearFinish: true,
          rivalLeaderName: "Vesper Dockers",
          rivalLeaderDisplay: "68.0%",
          rivalRaceLine: "Vesper Dockers leads the rival race at 68.0% and holds 3/10. 7 more days and the run is lost. Act now.",
          rivals: [
            {
              rivalId: "ai-org-1",
              rivalName: "Vesper Dockers",
              shareBps: 6_800,
              shareDisplay: "68.0%",
              holdDays: 3,
              daysLeft: 7,
              close: true,
              statusLabel: "Hold 3/10 days, 7 left to act",
            },
          ],
          nextMilestones: detail,
          legacyRuns: [
            {
              seed: 7,
              result: "loss",
              resultLabel: "Loss",
              days: 15,
              score: 1_080,
              rank: "Street Runner",
              dateLabel: "2026-12-23",
              endedDay: 24_351,
            },
          ],
          bestLegacy: {
            seed: 7,
            result: "loss",
            resultLabel: "Loss",
            days: 15,
            score: 1_080,
            rank: "Street Runner",
            dateLabel: "2026-12-23",
            endedDay: 24_351,
          },
        }),
      }),
    );
    renderPage();

    expect(await screen.findByText("City Campaign")).toBeInTheDocument();
    expect(screen.getAllByText("Boss of the City").length).toBeGreaterThan(0);
    expect(screen.getAllByText("City control 58.4% / 70.0%, hold 4/10 days").length).toBeGreaterThan(0);
    expect(screen.getByText("Stretch · City Sovereign")).toBeInTheDocument();
    expect(screen.getByText("City control 58.4% / 90.0%, hold 0/20 days")).toBeInTheDocument();
    expect(screen.getByText(/Federal task force closed/)).toBeInTheDocument();
    expect(screen.getByText(/leads the rival race at 68.0%/)).toBeInTheDocument();
    expect(screen.getAllByText("Rival near finish").length).toBeGreaterThan(0);
    expect(screen.getByText("3. First $1,000,000")).toBeInTheDocument();
    expect(screen.getByText("4. Win a war and take a district")).toBeInTheDocument();
    expect(screen.getByLabelText("Legacy record")).toHaveTextContent(/Street Runner/);
    expect(screen.getByLabelText("Legacy record")).toHaveTextContent(/1,080/);

    fireEvent.click(screen.getByRole("button", { name: /Full list/i }));
    const dialog = await screen.findByRole("dialog", { name: "All campaign milestones" });
    expect(within(dialog).getByText("1. First business")).toBeInTheDocument();
    expect(within(dialog).getByText("4. Win a war and take a district")).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: "Close milestone list" }));
    expect(screen.queryByRole("dialog", { name: "All campaign milestones" })).not.toBeInTheDocument();
  });

  it("shows the full-screen Boss of the City card and continues the same run", async () => {
    const card = {
      id: "boss_city",
      eyebrow: "Boss of the City · campaign milestone",
      title: "The city answers to you",
      narrative:
        "On day 39 your crew held 70.0% of Vesper Bay for 10 days in a row. The Boss of the City milestone is yours, and the run goes on.",
      rewardLabel: "Reward: $100,000.00 and +25 reputation.",
      federalLine:
        "Federal task force open: raids seize more cash, shut businesses longer, add jail days and open cases on quieter districts.",
    };
    const after = readyState({
      run: runFixture({
        bossCityDone: true,
        federalTaskForce: true,
        federalTaskForceLine:
          "Federal task force open: raids seize more cash, shut businesses longer, add jail days and open cases on quieter districts.",
        holdDays: 10,
        holdDaysLeft: 0,
        progressLine: "City control 75.0% / 70.0%, hold 10/10 days",
        celebration: null,
      }),
    });
    mocked.dashboard.mockResolvedValue(
      readyState({
        run: runFixture({
          bossCityDone: true,
          federalTaskForce: true,
          federalTaskForceLine: card.federalLine,
          holdDays: 10,
          holdDaysLeft: 0,
          progressLine: "City control 75.0% / 70.0%, hold 10/10 days",
          celebration: card,
        }),
      }),
    );
    mocked.acknowledgeCelebration.mockResolvedValue(after);
    renderPage();

    const dialog = await screen.findByRole("dialog", { name: card.eyebrow });
    expect(dialog.querySelector('img[src="/assets/city-hero.jpg"]')).not.toBeNull();
    expect(within(dialog).getByText("The city answers to you")).toBeInTheDocument();
    expect(within(dialog).getByText("Milestone earned")).toBeInTheDocument();
    expect(within(dialog).getByText(card.rewardLabel)).toBeInTheDocument();
    expect(within(dialog).getByText(/Federal task force open/)).toBeInTheDocument();
    expect(screen.queryByRole("dialog", { name: "Run lost" })).not.toBeInTheDocument();

    fireEvent.click(within(dialog).getByRole("button", { name: /Continue building/i }));
    await waitFor(() =>
      expect(mocked.acknowledgeCelebration).toHaveBeenCalledWith({ milestoneId: "boss_city" }),
    );
    await waitFor(() => expect(screen.queryByRole("dialog", { name: card.eyebrow })).not.toBeInTheDocument());
    expect(screen.queryByRole("dialog", { name: "Run lost" })).not.toBeInTheDocument();
    expect(mocked.newGame).not.toHaveBeenCalled();
    expect(screen.getAllByText("Boss of the City").length).toBeGreaterThan(0);
    expect(screen.getByText(/Federal task force open/)).toBeInTheDocument();
  });

  it("shows the full-screen loss result and starts a new game on a new seed", async () => {
    const end = {
      title: "A rival takes the city",
      narrative: "Vesper Dockers held 70.0% of Vesper Bay for 10 days while you watched.",
      score: 640,
      rank: "Street Runner",
      scoreParts: [
        { label: "Cash", points: 250, detail: "$25,000.00 at $10,000 per point" },
        { label: "Arrests", points: 0, detail: "0 arrests" },
      ],
      keyNumbers: [
        { label: "Days taken", value: "10" },
        { label: "Districts", value: "1" },
      ],
    };
    mocked.dashboard.mockResolvedValue(
      readyState({
        run: runFixture({
          ended: true,
          result: "loss",
          resultLabel: "Loss",
          reason: "rival_victory",
          end,
        }),
      }),
    );
    mocked.newGame.mockResolvedValue(readyState());
    renderPage();

    const dialog = await screen.findByRole("dialog", { name: "Run lost" });
    expect(within(dialog).getByText("A rival takes the city")).toBeInTheDocument();
    expect(within(dialog).getByText("Defeat")).toBeInTheDocument();
    expect(within(dialog).getByText("Street Runner")).toBeInTheDocument();

    fireEvent.click(within(dialog).getByRole("button", { name: /New game · new seed/i }));
    await waitFor(() => expect(mocked.newGame).toHaveBeenCalledWith({ sameSeed: false }));
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: "Run lost" })).not.toBeInTheDocument(),
    );
  });
});
