import { describe, expect, it } from "vitest";

import { appVersion, isTauriRuntime, IpcUnavailableError, sqliteProof } from "./ipc";

describe("ipc outside the desktop shell", () => {
  it("detects that the Tauri runtime is absent in jsdom", () => {
    expect(isTauriRuntime()).toBe(false);
  });

  it("rejects commands with a typed error instead of faking data", async () => {
    await expect(sqliteProof()).rejects.toBeInstanceOf(IpcUnavailableError);
    await expect(appVersion()).rejects.toBeInstanceOf(IpcUnavailableError);
  });
});
