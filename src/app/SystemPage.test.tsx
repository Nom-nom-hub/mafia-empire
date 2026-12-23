import { render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import * as ipc from "../lib/ipc";
import { App } from "./App";

vi.mock("../lib/ipc", () => ({
  isTauriRuntime: vi.fn(),
  appVersion: vi.fn(),
  appHealth: vi.fn(),
  sqliteProof: vi.fn(),
  IpcUnavailableError: class IpcUnavailableError extends Error {},
}));

const mocked = vi.mocked(ipc);

function connected() {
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

  it("shows the shell with the Home tab active and other tabs disabled", async () => {
    connected();
    render(<App />);

    const home = screen.getByRole("button", { name: "Home" });
    expect(home).toHaveAttribute("aria-current", "page");
    expect(home).toBeEnabled();

    const crimes = screen.getByRole("button", { name: "Crimes" });
    expect(crimes).toBeDisabled();

    const nav = screen.getByRole("navigation", { name: "Main" });
    expect(within(nav).getByRole("button", { name: "Home" })).toHaveAttribute("aria-current", "page");
    expect(screen.getAllByText("THE MAFIA EMPIRE").length).toBeGreaterThan(0);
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
    mocked.isTauriRuntime.mockReturnValue(false);
    render(<App />);

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(/Desktop shell not detected/);
    expect(screen.getAllByText("Not connected").length).toBeGreaterThan(0);
    expect(mocked.sqliteProof).not.toHaveBeenCalled();
  });
});
