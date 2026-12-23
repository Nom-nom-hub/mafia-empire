import { render, screen, within } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";

import * as ipc from "../../lib/ipc";
import { TerritoryPage } from "./TerritoryPage";
import { readyState } from "./testFixtures";

vi.mock("../../lib/ipc", () => ({
  dashboard: vi.fn(),
}));

const mocked = vi.mocked(ipc);

function renderPage() {
  return render(
    <MemoryRouter initialEntries={["/territory"]}>
      <TerritoryPage />
    </MemoryRouter>,
  );
}

describe("TerritoryPage", () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it("lists every district with type, flavour, claim cost, city share and control", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    renderPage();

    expect(await screen.findByRole("heading", { name: "Districts" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Territory" })).toHaveAttribute("aria-current", "page");
    expect(screen.getByText("2 districts in Vesper Bay. Claims open in a later phase; costs and shares are live from the content pack.")).toBeInTheDocument();

    const lantern = screen.getByRole("region", { name: "District: Lantern Quarter" });
    expect(within(lantern).getByRole("heading", { name: "Lantern Quarter" })).toBeInTheDocument();
    expect(within(lantern).getByText("Nightlife")).toBeInTheDocument();
    expect(
      within(lantern).getByText("Bars, clubs and late-night money on the old waterfront."),
    ).toBeInTheDocument();
    expect(within(lantern).getByText("$55,000.00")).toBeInTheDocument();
    expect(within(lantern).getByText("12.0%")).toBeInTheDocument();
    expect(within(lantern).getByText("$2,400.00/day")).toBeInTheDocument();
    expect(within(lantern).getByText("Vito Moretti Family · 50%")).toBeInTheDocument();
    expect(within(lantern).getByText("Borders: Harbor Row, Maple Heights")).toBeInTheDocument();

    const harbor = screen.getByRole("region", { name: "District: Harbor Row" });
    expect(within(harbor).getByText("Docks")).toBeInTheDocument();
    expect(within(harbor).getByText("Vesper Dockers · 65%")).toBeInTheDocument();
    expect(within(harbor).getByText("$45,000.00")).toBeInTheDocument();
    expect(within(harbor).getByText("11.0%")).toBeInTheDocument();
  });

  it("offers a clear error and retry when the engine call fails", async () => {
    mocked.dashboard.mockRejectedValueOnce(new Error("engine offline"));
    renderPage();
    expect(await screen.findByText("engine offline")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "We could not open the districts" })).toBeInTheDocument();
    mocked.dashboard.mockResolvedValue(readyState());
    screen.getByRole("button", { name: "Try again" }).click();
    expect(await screen.findByRole("heading", { name: "Districts" })).toBeInTheDocument();
  });
});
