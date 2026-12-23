import { render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import * as ipc from "../lib/ipc";
import { App } from "./App";
import { readyState } from "./dashboard/testFixtures";

vi.mock("../lib/ipc", () => ({
  dashboard: vi.fn(),
  isTauriRuntime: vi.fn(),
  appVersion: vi.fn(),
  appHealth: vi.fn(),
  sqliteProof: vi.fn(),
  IpcUnavailableError: class IpcUnavailableError extends Error {},
}));

const mocked = vi.mocked(ipc);

function connected() {
  mocked.dashboard.mockResolvedValue(readyState());
  mocked.isTauriRuntime.mockReturnValue(true);
  mocked.appVersion.mockResolvedValue({
    name: "Mafia Empire",
    version: "1.0.0",
    protocolVersion: "1.0.0",
    rulesVersion: 1,
    schemaVersion: 1,
    saveFormatVersion: 1,
  });
  mocked.appHealth.mockResolvedValue("ok");
  mocked.sqliteProof.mockResolvedValue({
    dbPath: "/data/worlds/proof.db",
    schemaVersion: 1,
    worldId: "00000000-0000-7000-8000-000000000001",
    saveId: "proof-save-1",
    saveFormatVersion: 1,
    contentVersion: "0.0.1",
    saveRoundtripOk: true,
    integrityOk: true,
    saveCount: 1,
  });
}

describe("SystemPage", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    window.location.hash = "#/system";
  });

  it("shows the live dashboard nav with every tab enabled and no Marketplace tab", async () => {
    connected();
    render(<App />);

    const nav = await screen.findByRole("navigation", { name: "Main" });
    expect(within(nav).getByRole("button", { name: "Home" })).toBeEnabled();
    expect(within(nav).getByRole("button", { name: "Crimes" })).toBeEnabled();
    expect(within(nav).getByRole("button", { name: "More" })).toBeEnabled();
    expect(within(nav).queryByRole("button", { name: "Marketplace" })).not.toBeInTheDocument();
    expect(screen.getAllByText("THE MAFIA EMPIRE").length).toBeGreaterThan(0);
    expect(screen.getByText("System & Storage")).toBeInTheDocument();
  });

  it("shows the SQLite proof read back from the engine", async () => {
    connected();
    render(<App />);

    expect(await screen.findByText("/data/worlds/proof.db")).toBeInTheDocument();
    expect(screen.getAllByText("Verified").length).toBeGreaterThan(0);
    expect(screen.getByText("v1 (migration 0001_init applied)")).toBeInTheDocument();
    expect(screen.getByText("proof-save-1")).toBeInTheDocument();
    expect(screen.getByText("Mafia Empire 1.0.0")).toBeInTheDocument();
  });

  it("shows an honest error state when the desktop shell is not connected", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    mocked.isTauriRuntime.mockReturnValue(false);
    render(<App />);

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(/Desktop shell not detected/);
    expect(screen.getAllByText("Not connected").length).toBeGreaterThan(0);
    expect(mocked.sqliteProof).not.toHaveBeenCalled();
  });
});
