import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import * as ipc from "../../lib/ipc";
import type { DashboardState } from "../../lib/ipc";
import { DashboardPage } from "./DashboardPage";
import { creationOptions, dashboardView, loadInfo, readyState } from "./testFixtures";

vi.mock("../../lib/ipc", () => ({
  dashboard: vi.fn(),
  createSoloWorld: vi.fn(),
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
    expect(screen.getByText("25.0%")).toBeInTheDocument();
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

  it("answers later-phase quick actions with an honest notice instead of doing nothing", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    renderPage();

    fireEvent.click(await screen.findByRole("button", { name: "Recruit Member" }));
    const notice = await screen.findByRole("status");
    expect(notice).toHaveTextContent(/opens in a later phase/i);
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
});
