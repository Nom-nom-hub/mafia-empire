import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";

import * as ipc from "../../lib/ipc";
import type { DashboardView, PressRivalResult } from "../../lib/ipc";
import { WarsPage } from "./WarsPage";
import { dashboardView, readyState } from "./testFixtures";

vi.mock("../../lib/ipc", () => ({
  dashboard: vi.fn(),
  pressRival: vi.fn(),
}));

const mocked = vi.mocked(ipc);

function renderPage() {
  return render(
    <MemoryRouter initialEntries={["/wars"]}>
      <WarsPage />
    </MemoryRouter>,
  );
}

function pressedDockersDashboard(): DashboardView {
  const base = dashboardView();
  return dashboardView({
    territory: {
      ...base.territory,
      rivals: base.territory.rivals.map((rival) =>
        rival.id === "ai-org-1"
          ? {
              ...rival,
              pressed: true,
              pressedDaysLeft: 3,
              stance: "hostile",
              stanceLabel: "Hostile",
              stanceDetail: "Hostile: pressed by your crew until the pressure ends.",
              claimCadenceLabel: "Pressed: claims every day",
              canPress: false,
              pressBlockReason: "You are already pressing Vesper Dockers. Pressure ends in 3 day(s).",
            }
          : rival,
      ),
    },
  });
}

describe("WarsPage", () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it("lists five rivals with crest, stance and press buttons", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    renderPage();

    expect(await screen.findByRole("heading", { name: "Wars" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Wars" })).toHaveAttribute("aria-current", "page");
    expect(screen.getByRole("region", { name: "How pressing works" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "How pressing works" })).toHaveTextContent(
      "No rival may take your last district, pressed or not.",
    );

    const panel = screen.getByRole("region", { name: "Rivals" });
    expect(within(panel).getAllByRole("listitem")).toHaveLength(5);
    const dockers = within(panel).getByRole("listitem", { name: "Rival: Vesper Dockers" });
    expect(within(dockers).getByText("Cautious")).toBeInTheDocument();
    expect(within(dockers).getByText("Neutral")).toBeInTheDocument();
    expect(within(dockers).getByText("1 district · Harbor Row")).toBeInTheDocument();
    expect(within(dockers).getByText("Cash $162,000.00")).toBeInTheDocument();
    expect(within(dockers).getByText(/Prefers Docks/)).toBeInTheDocument();
    expect(within(dockers).getByRole("button", { name: "Press rival" })).toBeEnabled();
    const crimson = within(panel).getByRole("listitem", { name: "Rival: Crimson Court" });
    expect(within(crimson).getByText("Aggressive")).toBeInTheDocument();
    expect(within(crimson).getByText(/Claims every day/)).toBeInTheDocument();
  });

  it("confirms the plain risk and presses a rival", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    const result: PressRivalResult = {
      notice: {
        action: "press",
        rivalId: "ai-org-1",
        rivalName: "Vesper Dockers",
        title: "Rival pressed",
        message:
          "You are now pressing Vesper Dockers for 3 days. It is hostile and claims every day if it can afford to, targeting your districts first. Hostile rivals may raid one of your districts each day, at most one raid in total per day. Your last district is still safe.",
        pressedUntilTick: 29_970_901,
        pressedDays: 3,
        stateHash: "c".repeat(64),
      },
      dashboard: pressedDockersDashboard(),
    };
    mocked.pressRival.mockResolvedValue(result);
    renderPage();

    const panel = await screen.findByRole("region", { name: "Rivals" });
    const dockers = within(panel).getByRole("listitem", { name: "Rival: Vesper Dockers" });
    fireEvent.click(within(dockers).getByRole("button", { name: "Press rival" }));

    const dialog = screen.getByRole("dialog", { name: "Confirm pressing a rival" });
    expect(within(dialog).getByRole("heading", { name: "Press Vesper Dockers?" })).toBeInTheDocument();
    expect(within(dialog).getByText(/For 3 days Vesper Dockers is hostile and claims a district every day/)).toBeInTheDocument();
    expect(within(dialog).getByText(/it targets your districts first/)).toBeInTheDocument();
    expect(within(dialog).getByText(/While hostile it may raid one of your districts each day/)).toBeInTheDocument();
    expect(within(dialog).getByText(/It still can never take your last district/)).toBeInTheDocument();
    expect(within(dialog).getByText(/Pressing costs no cash and takes no district by itself/)).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: "Press Vesper Dockers" }));

    await waitFor(() => {
      expect(mocked.pressRival).toHaveBeenCalledWith({ rivalId: "ai-org-1" });
    });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: "Confirm pressing a rival" })).not.toBeInTheDocument();
    });
    const updated = screen.getByRole("listitem", { name: "Rival: Vesper Dockers" });
    expect(within(updated).getByText("Hostile")).toBeInTheDocument();
    expect(within(updated).getByText("Pressed · 3d left")).toBeInTheDocument();
    expect(within(updated).getByText(/Pressed: claims every day/)).toBeInTheDocument();
    expect(within(updated).getByRole("button", { name: "Press rival" })).toBeDisabled();
    expect(screen.getByRole("status")).toHaveTextContent("You are now pressing Vesper Dockers for 3 days.");
  });

  it("shows the engine refusal inside the dialog and keeps the rival unchanged", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    mocked.pressRival.mockRejectedValue(
      new Error("You are already pressing Vesper Dockers. Pressure ends in 3 day(s)."),
    );
    renderPage();

    const panel = await screen.findByRole("region", { name: "Rivals" });
    const dockers = within(panel).getByRole("listitem", { name: "Rival: Vesper Dockers" });
    fireEvent.click(within(dockers).getByRole("button", { name: "Press rival" }));
    const dialog = screen.getByRole("dialog", { name: "Confirm pressing a rival" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Press Vesper Dockers" }));

    expect(await within(dialog).findByRole("alert")).toHaveTextContent("You are already pressing Vesper Dockers");
    expect(screen.getByRole("dialog", { name: "Confirm pressing a rival" })).toBeInTheDocument();
    expect(within(dockers).getByText("Neutral")).toBeInTheDocument();
  });

  it("offers a clear error and retry when the engine call fails", async () => {
    mocked.dashboard.mockRejectedValueOnce(new Error("engine offline"));
    renderPage();
    expect(await screen.findByText("engine offline")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "We could not open the Wars screen" })).toBeInTheDocument();
    mocked.dashboard.mockResolvedValue(readyState());
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("heading", { name: "Wars" })).toBeInTheDocument();
  });
});
