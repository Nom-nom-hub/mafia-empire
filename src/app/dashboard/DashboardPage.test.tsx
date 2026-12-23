import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import * as ipc from "../../lib/ipc";
import type { CreationOptions, DashboardState, DashboardView } from "../../lib/ipc";
import { DashboardPage } from "./DashboardPage";

vi.mock("../../lib/ipc", () => ({
  dashboard: vi.fn(),
  createSoloWorld: vi.fn(),
}));

const mocked = vi.mocked(ipc);

function creationOptions(): CreationOptions {
  const pairs: [string, string][] = [
    ["strength", "Strength"],
    ["agility", "Agility"],
    ["endurance", "Endurance"],
    ["intellect", "Intellect"],
    ["cunning", "Cunning"],
    ["charisma", "Charisma"],
    ["connections", "Connections"],
    ["nerve", "Nerve"],
    ["streetwise", "Streetwise"],
  ];
  const attributes = pairs.map(([id, label]) => ({ id, label, description: `${label} description` }));
  return {
    worldName: "Vesper Bay",
    cityName: "Vesper Bay",
    attributeBudget: 45,
    attributeMin: 1,
    attributeMax: 100,
    attributes,
    backgrounds: [
      {
        id: "street_kid",
        label: "Street Kid",
        description: "Raised on the block.",
        preset: attributes.map((attribute, index) => ({ attribute: attribute.id, value: index === 0 ? 6 : 5 })),
      },
    ],
    portraits: [
      { id: "boss", label: "The Boss" },
      { id: "fixer", label: "The Fixer" },
    ],
    startingCashCents: 7_500_000,
    startingCashDisplay: "$75,000.00",
    startingTokens: 10,
  };
}

function dashboardView(): DashboardView {
  const attributes = ["Strength", "Agility", "Endurance", "Intellect", "Cunning", "Charisma", "Connections", "Nerve", "Streetwise"].map(
    (label, index) => ({ id: label.toLowerCase(), label, value: index === 0 ? 6 : 5 }),
  );
  return {
    world: {
      id: "world-1",
      name: "Vesper Bay",
      mode: "solo",
      cityId: "vesper_bay",
      cityName: "Vesper Bay",
      districtName: "Lantern Quarter",
      tick: 29_966_581,
      nowMs: 1_797_994_866_637,
      day: 20_810,
      week: 2_972,
      season: 371,
      seasonLabel: "Season 372",
      nextTickSeconds: 53,
      nextDaySeconds: 3_600,
      weather: { code: "overcast", label: "Overcast", tempC: 24, display: "Overcast, 24°C" },
    },
    player: { id: "player-1", displayName: "Alex", role: "host" },
    character: {
      id: "char-1",
      name: "Vito Moretti",
      background: "street_kid",
      backgroundLabel: "Street Kid",
      portraitId: "boss",
      rankId: "associate",
      rankName: "Associate",
      rankIndex: 1,
      nextRankName: "Runner",
      xp: 250,
      xpForNextRank: 900,
      level: 2,
      xpForNextLevel: 400,
      xpProgressBps: 5_000,
      attributePoints: 1,
      skillPoints: 1,
      reputation: 0,
      loyaltyBps: 6_000,
      homeDistrict: "Lantern Quarter",
      attributes,
      profileRows: [
        { key: "reputation", label: "Reputation", value: "0", icon: "star", accent: "gold" },
        { key: "respect", label: "Respect", value: "10", icon: "shield", accent: "gold" },
        { key: "money", label: "Money", value: "$25,000.00", icon: "dollar", accent: "cash" },
        { key: "rank", label: "Rank", value: "Associate", icon: "crown", accent: "gold" },
        { key: "crew", label: "Crew", value: "1 member", icon: "users", accent: "neutral" },
      ],
    },
    resources: {
      cashCents: 2_500_000,
      cashDisplay: "$25,000.00",
      cashPerHourCents: 9_767,
      cashPerHourDisplay: "+$97.67/hr",
      tokens: 10,
      tokensDisplay: "10",
      respect: 10,
      respectDisplay: "10",
      loyaltyBps: 6_000,
      loyaltyDisplay: "60% Loyalty",
    },
    progression: {
      title: "Empire Progression",
      blurb: "Earned by playing. Never bought.",
      tokens: 10,
      tokensGoal: 100,
      tokensDisplay: "10 / 100",
      tokensProgressBps: 1_000,
      xp: 250,
      xpNextRank: 900,
      xpDisplay: "250 / 400 XP",
      xpProgressBps: 5_000,
    },
    organization: {
      id: "org-player",
      name: "Vito Moretti Family",
      tag: "VMF",
      memberCount: 1,
      respect: 10,
      leaderName: "Vito Moretti",
      crestId: "lion",
      homeDistrict: "Lantern Quarter",
      members: [{ name: "Vito Moretti", rankName: "Leader", leader: true }],
    },
    businesses: [
      {
        id: "biz-corner-bar",
        defId: "corner_bar",
        name: "Corner Bar",
        districtName: "Lantern Quarter",
        ownerLabel: "Personal",
        tier: 0,
        status: "operating",
        statusLabel: "Active",
        active: true,
        incomePerDayCents: 60_400,
        incomePerDayDisplay: "$604.00/day",
        incomePerHourDisplay: "+$25.17/hr",
        purchaseDisplay: "$50,000.00",
        thumbnailId: "corner_bar",
      },
    ],
    counts: { businesses: 1, properties: 0, crimesDone: 0, arrests: 0 },
    territory: {
      shareBps: 2_500,
      shareDisplay: "25.0%",
      controlledDistricts: 1,
      totalDistricts: 2,
      summary: "Your crew controls 1 of 2 districts in Vesper Bay. Rival crews hold the rest.",
      districts: [
        {
          id: "lantern_quarter",
          name: "Lantern Quarter",
          controlBps: 5_000,
          controllerName: "Vito Moretti Family",
          controlledByPlayer: true,
        },
        {
          id: "harbor_row",
          name: "Harbor Row",
          controlBps: 6_500,
          controllerName: "Vesper Dockers",
          controlledByPlayer: false,
        },
      ],
    },
    events: [
      {
        id: 1,
        defId: "port_strike",
        title: "Port Strike",
        description: "Dock workers walk out.",
        scopeLabel: "City",
        style: "crimson",
        thumbnailId: "port_strike",
        endsTick: 29_968_021,
        endsInSeconds: 86_400,
        endsInDisplay: "Ends in 1d 0h",
        active: true,
      },
    ],
    activity: [
      {
        id: 6,
        kind: "event",
        icon: "zap",
        accent: "crimson",
        title: "Port Strike started",
        detail: "Dock workers walk out.",
        atTick: 29_966_581,
        timeLabel: "just now",
      },
    ],
    stats: [
      { key: "cash", label: "Cash", value: "$25,000.00", icon: "dollar", accent: "cash" },
      { key: "territory", label: "Territory", value: "25.0% · 1 of 2", icon: "map", accent: "crimson" },
    ],
    chat: {
      connected: false,
      statusLabel: "Solo world",
      message: "Chat needs a connected world.",
      hint: "Host or join a multiplayer world to chat.",
    },
    notifications: {
      unread: 1,
      items: [{ id: "notification-1", kind: "world", title: "Welcome to Vesper Bay", read: false }],
    },
  };
}

function readyState(): DashboardState {
  return {
    kind: "ready",
    dashboard: dashboardView(),
    load: {
      source: "main",
      label: "Loaded from the main save.",
      usedBackup: false,
      backupName: null,
      stateHash: "7c206062654563dd2d421c0ab3971bdc3735da7d66d26a0d5afb75f5d333aaa0",
    },
  };
}

describe("DashboardPage", () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it("renders the dashboard with real engine values and no fake numbers", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    render(<DashboardPage />);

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
    expect(screen.getByRole("button", { name: "Start a Job" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Home" })).toHaveAttribute("aria-current", "page");
    expect(mocked.dashboard).toHaveBeenCalledTimes(1);
    expect(mocked.createSoloWorld).not.toHaveBeenCalled();
  });

  it("answers quick action clicks with an honest notice instead of doing nothing", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    render(<DashboardPage />);

    fireEvent.click(await screen.findByRole("button", { name: "Start a Job" }));
    const notice = await screen.findByRole("status");
    expect(notice).toHaveTextContent(/opens in a later phase/i);
  });

  it("shows plain load error text and retries", async () => {
    mocked.dashboard
      .mockRejectedValueOnce(
        new Error(
          "We could not open your world. The main save is damaged, and no good backup was found. Nothing was deleted: your files are still in /data.",
        ),
      )
      .mockResolvedValueOnce(readyState());
    render(<DashboardPage />);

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
    render(<DashboardPage />);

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
    render(<DashboardPage />);

    fireEvent.change(await screen.findByLabelText("Your name (player)"), { target: { value: "Alex" } });
    fireEvent.change(screen.getByLabelText("Character name"), { target: { value: "Vito Moretti" } });
    fireEvent.click(screen.getByRole("button", { name: "Decrease Strength" }));
    fireEvent.click(screen.getByRole("button", { name: "Found my empire" }));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(/already exists/);
  });
});
