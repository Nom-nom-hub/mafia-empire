import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import * as ipc from "../../lib/ipc";
import { EventsPage } from "./EventsPage";
import { HelpPage } from "./HelpPage";
import { ProgressionPage } from "./ProgressionPage";
import { dashboardView, readyState } from "./testFixtures";

vi.mock("../../lib/ipc", () => ({
  dashboard: vi.fn(),
  buyCampaignPerk: vi.fn(),
  isTauriRuntime: vi.fn(),
  appVersion: vi.fn(),
  appHealth: vi.fn(),
  sqliteProof: vi.fn(),
  IpcUnavailableError: class IpcUnavailableError extends Error {},
}));

const mocked = vi.mocked(ipc);

function renderRoute(path: string, element: ReactNode) {
  return render(
    <MemoryRouter initialEntries={[path]}>
      <Routes>
        <Route path={path} element={element} />
        <Route path="/" element={<div>Empire home</div>} />
      </Routes>
    </MemoryRouter>,
  );
}

describe("EventsPage", () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("lists every real active event with its timer, scope and description", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    renderRoute("/events", <EventsPage />);

    expect(await screen.findByRole("heading", { name: "Active Events" })).toBeInTheDocument();
    expect(screen.getByText("Port Strike")).toBeInTheDocument();
    expect(screen.getByText("Dock workers walk out.")).toBeInTheDocument();
    expect(screen.getByText("Ends in 1d 0h")).toBeInTheDocument();
    expect(screen.getAllByText("City").length).toBeGreaterThan(0);
    expect(screen.getByText(/1 event is running in Vesper Bay/)).toBeInTheDocument();
    expect(screen.queryByText(/later phase/i)).not.toBeInTheDocument();
  });

  it("shows a real empty state when no event is running", async () => {
    mocked.dashboard.mockResolvedValue(readyState({ events: [] }));
    renderRoute("/events", <EventsPage />);

    expect(await screen.findByText("No active events in this world.")).toBeInTheDocument();
  });

  it("returns to the Empire home screen from the back button", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    renderRoute("/events", <EventsPage />);

    fireEvent.click(await screen.findByRole("button", { name: "Back to Empire" }));
    expect(await screen.findByText("Empire home")).toBeInTheDocument();
  });

  it("refreshes event timers when they reach zero and shows the engine end state", async () => {
    vi.useFakeTimers();
    const base = dashboardView();
    const running = readyState({
      events: [{ ...base.events[0]!, endsInSeconds: 5, endsInDisplay: "Ends in 0m 5s", active: true }],
    });
    const ended = readyState({ events: [] });
    mocked.dashboard.mockResolvedValueOnce(running).mockResolvedValue(ended);
    renderRoute("/events", <EventsPage />);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(10);
    });
    expect(screen.getByText("Ends in 0m 5s")).toBeInTheDocument();

    await act(async () => {
      await vi.advanceTimersByTimeAsync(5_000);
    });
    expect(mocked.dashboard.mock.calls.length).toBeGreaterThanOrEqual(2);
    expect(screen.queryByText("Ends in 0m 5s")).not.toBeInTheDocument();
    expect(screen.getByText("No active events in this world.")).toBeInTheDocument();
  });
});

describe("ProgressionPage", () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it("shows real token and XP progress plus every campaign milestone", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    renderRoute("/progression", <ProgressionPage />);

    expect(await screen.findByRole("heading", { name: "Campaign Tracks" })).toBeInTheDocument();
    expect(screen.getAllByText("Empire Progression").length).toBeGreaterThan(0);
    expect(screen.getAllByText("10 / 100").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Empire Tokens").length).toBeGreaterThan(0);
    expect(screen.getByText("2/6 done")).toBeInTheDocument();
    expect(screen.getByText("1. First business")).toBeInTheDocument();
    expect(screen.getByText("9. Boss of the City")).toBeInTheDocument();
    expect(screen.getByText("10. City Sovereign (stretch goal)")).toBeInTheDocument();
    expect(screen.getByText("Done day 1")).toBeInTheDocument();
    expect(screen.getByRole("progressbar", { name: "Empire Tokens progress" })).toHaveAttribute(
      "aria-valuenow",
      "10",
    );
  });

  it("shows permanent perks on the same page and buys one with earned tokens", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    mocked.buyCampaignPerk.mockResolvedValue({
      notice: { message: "Bought Energy Reserve I." },
    } as unknown as Awaited<ReturnType<typeof ipc.buyCampaignPerk>>);
    renderRoute("/progression", <ProgressionPage />);

    expect(await screen.findByText("Permanent Perks")).toBeInTheDocument();
    const buyButtons = screen.getAllByRole("button", { name: "Buy" });
    fireEvent.click(buyButtons[0]!);
    await waitFor(() =>
      expect(mocked.buyCampaignPerk).toHaveBeenCalledWith({ perkId: "energy_reserve_1" }),
    );
    expect(await screen.findByRole("status")).toHaveTextContent("Bought Energy Reserve I.");
  });

  it("labels the XP bar with the same level goal that the bar measures", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    renderRoute("/progression", <ProgressionPage />);

    expect(await screen.findByText("Level 2 progress")).toBeInTheDocument();
    expect(screen.getByText("250 / 400 XP")).toBeInTheDocument();
    expect(screen.queryByText("250 / 900 XP")).not.toBeInTheDocument();
    expect(screen.getByRole("progressbar", { name: "Experience progress" })).toHaveAttribute(
      "aria-valuenow",
      "50",
    );
    expect(screen.getByText(/Rank Associate · Level 2 · next rank Runner\./)).toBeInTheDocument();
  });

  it("shows a real top-rank line when there is no next rank", async () => {
    const base = dashboardView();
    mocked.dashboard.mockResolvedValue(
      readyState({
        character: {
          ...base.character,
          rankName: "Don",
          nextRankName: null,
          level: 100,
          xp: 1_000_000,
          xpForNextLevel: 980_100,
          xpProgressBps: 10_000,
        },
        progression: {
          ...base.progression,
          xp: 1_000_000,
          xpNextRank: null,
          xpDisplay: "1000000 XP · top rank",
          xpProgressBps: 10_000,
        },
      }),
    );
    renderRoute("/progression", <ProgressionPage />);

    expect(await screen.findByText("1,000,000 XP · top level")).toBeInTheDocument();
    expect(screen.getByText(/Rank Don · Level 100 · top rank reached\./)).toBeInTheDocument();
    expect(screen.queryByText(/next rank \./)).not.toBeInTheDocument();
  });
});

describe("HelpPage", () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it("explains real controls, saves, campaign and loss rules without placeholder wording", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    renderRoute("/help", <HelpPage />);

    expect(await screen.findByRole("heading", { name: "Help & Controls" })).toBeInTheDocument();
    expect(screen.getByText("Saves and backups")).toBeInTheDocument();
    expect(screen.getByText(/The game saves automatically/)).toBeInTheDocument();
    expect(screen.getByText(/headless proof database \(worlds\\proof\.db\)/)).toBeInTheDocument();
    expect(screen.getByText(/The proof database is separate from the live save/)).toBeInTheDocument();
    expect(screen.getByText(/Recruit Member opens the Crew screen/)).toBeInTheDocument();
    expect(screen.getByText("How a Run Is Lost")).toBeInTheDocument();
    const lossParagraph = screen.getByText(/A lost run freezes the world/);
    expect(lossParagraph).toHaveClass("text-ink-2");
    expect(lossParagraph).not.toHaveClass("text-ink-3");
    expect(screen.queryByText(/later phase|not built|coming soon|Phase [0-9]/i)).not.toBeInTheDocument();
  });

  it("uses the live dashboard nav and returns home", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    renderRoute("/help", <HelpPage />);

    expect(await screen.findByRole("navigation", { name: "Main" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Back to Empire" }));
    expect(await screen.findByText("Empire home")).toBeInTheDocument();
    expect(screen.queryByText(/later phase/i)).not.toBeInTheDocument();
  });
});

describe("New screen fixtures", () => {
  it("keep the dashboard events fixture non-empty for the list test", () => {
    expect(dashboardView().events).toHaveLength(1);
  });
});
