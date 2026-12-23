import { fireEvent, render, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";

import * as ipc from "../../lib/ipc";
import { EventsPage } from "./EventsPage";
import { HelpPage } from "./HelpPage";
import { ProgressionPage } from "./ProgressionPage";
import { dashboardView, readyState } from "./testFixtures";

vi.mock("../../lib/ipc", () => ({
  dashboard: vi.fn(),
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
    expect(screen.getByText(/Recruit Member opens the Crew screen/)).toBeInTheDocument();
    expect(screen.getByText("How a Run Is Lost")).toBeInTheDocument();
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
