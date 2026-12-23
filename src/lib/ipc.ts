import { invoke } from "@tauri-apps/api/core";

/** Identity of the running build. Mirrors `me_app::AppInfo`. */
export interface AppInfo {
  name: string;
  version: string;
  protocolVersion: string;
  rulesVersion: number;
  schemaVersion: number;
  saveFormatVersion: number;
}

/** Result of the SQLite proof. Mirrors `me_app::SqliteProbe`. */
export interface SqliteProbe {
  dbPath: string;
  schemaVersion: number;
  worldId: string;
  saveId: string;
  saveFormatVersion: number;
  contentVersion: string;
  saveRoundtripOk: boolean;
  integrityOk: boolean;
  saveCount: number;
}

export class IpcUnavailableError extends Error {
  constructor() {
    super(
      "The desktop shell is not connected. This view must run inside the Tauri app.",
    );
    this.name = "IpcUnavailableError";
  }
}

/** True when the page runs inside the Tauri webview. */
export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function call<T>(command: string): Promise<T> {
  if (!isTauriRuntime()) {
    return Promise.reject(new IpcUnavailableError());
  }
  return invoke<T>(command);
}

/** Version and contract numbers of the running build. */
export function appVersion(): Promise<AppInfo> {
  return call<AppInfo>("app_version");
}

/** Liveness check for the IPC bridge. */
export function appHealth(): Promise<string> {
  return call<string>("app_health");
}

/** Open the world database, apply the migration and read back the save. */
export function sqliteProof(): Promise<SqliteProbe> {
  return call<SqliteProbe>("sqlite_proof");
}
