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

/** Mirrors `me_app::world::LoadInfo`. */
export interface LoadInfo {
  source: "main" | "backup";
  label: string;
  usedBackup: boolean;
  backupName: string | null;
  stateHash: string;
}

export interface AttributeOption {
  id: string;
  label: string;
  description: string;
}

export interface AttributeValue {
  attribute: string;
  value: number;
}

export interface BackgroundOption {
  id: string;
  label: string;
  description: string;
  preset: AttributeValue[];
}

export interface PortraitOption {
  id: string;
  label: string;
}

/** Mirrors `me_app::world::CreationOptions`. */
export interface CreationOptions {
  worldName: string;
  cityName: string;
  attributeBudget: number;
  attributeMin: number;
  attributeMax: number;
  attributes: AttributeOption[];
  backgrounds: BackgroundOption[];
  portraits: PortraitOption[];
  startingCashCents: number;
  startingCashDisplay: string;
  startingTokens: number;
}

/** Body for `create_world`. Mirrors `me_app::world::CreateWorldRequest`. */
export interface CreateWorldRequest {
  playerName: string;
  characterName: string;
  background: string;
  portraitId: string;
  attributes: AttributeValue[];
}

export interface WeatherView {
  code: string;
  label: string;
  tempC: number;
  display: string;
}

export interface WorldView {
  id: string;
  name: string;
  mode: string;
  cityId: string;
  cityName: string;
  districtName: string;
  tick: number;
  nowMs: number;
  day: number;
  week: number;
  season: number;
  seasonLabel: string;
  nextTickSeconds: number;
  nextDaySeconds: number;
  weather: WeatherView;
}

export interface StatView {
  key: string;
  label: string;
  value: string;
  icon: string;
  accent: string;
}

export interface AttributeView {
  id: string;
  label: string;
  value: number;
}

export interface CharacterView {
  id: string;
  name: string;
  background: string;
  backgroundLabel: string;
  portraitId: string;
  rankId: string;
  rankName: string;
  rankIndex: number;
  nextRankName: string | null;
  xp: number;
  xpForNextRank: number | null;
  level: number;
  xpForNextLevel: number;
  xpProgressBps: number;
  attributePoints: number;
  skillPoints: number;
  reputation: number;
  loyaltyBps: number;
  homeDistrict: string;
  attributes: AttributeView[];
  profileRows: StatView[];
}

export interface ResourcesView {
  cashCents: number;
  cashDisplay: string;
  cashPerHourCents: number;
  cashPerHourDisplay: string;
  tokens: number;
  tokensDisplay: string;
  respect: number;
  respectDisplay: string;
  loyaltyBps: number;
  loyaltyDisplay: string;
}

export interface ProgressionView {
  title: string;
  blurb: string;
  tokens: number;
  tokensGoal: number;
  tokensDisplay: string;
  tokensProgressBps: number;
  xp: number;
  xpNextRank: number | null;
  xpDisplay: string;
  xpProgressBps: number;
}

export interface MemberView {
  name: string;
  rankName: string;
  leader: boolean;
}

export interface OrganizationView {
  id: string;
  name: string;
  tag: string;
  memberCount: number;
  respect: number;
  leaderName: string;
  crestId: string;
  homeDistrict: string;
  members: MemberView[];
}

export interface BusinessView {
  id: string;
  defId: string;
  name: string;
  districtName: string;
  ownerLabel: string;
  tier: number;
  status: string;
  statusLabel: string;
  active: boolean;
  incomePerDayCents: number;
  incomePerDayDisplay: string;
  incomePerHourDisplay: string;
  purchaseDisplay: string;
  thumbnailId: string;
}

export interface TerritoryView {
  shareBps: number;
  shareDisplay: string;
  controlledDistricts: number;
  totalDistricts: number;
  summary: string;
  districts: {
    id: string;
    name: string;
    controlBps: number;
    controllerName: string;
    controlledByPlayer: boolean;
  }[];
}

export interface EventView {
  id: number;
  defId: string;
  title: string;
  description: string;
  scopeLabel: string;
  style: "crimson" | "gold";
  thumbnailId: string;
  endsTick: number;
  endsInSeconds: number;
  endsInDisplay: string;
  active: boolean;
}

export interface ActivityView {
  id: number;
  kind: string;
  icon: string;
  accent: string;
  title: string;
  detail: string;
  atTick: number;
  timeLabel: string;
}

export interface ChatView {
  connected: boolean;
  statusLabel: string;
  message: string;
  hint: string;
}

export interface NotificationView {
  id: string;
  kind: string;
  title: string;
  read: boolean;
}

/** Mirrors `me_app::world::DashboardView`. One call feeds the whole screen. */
export interface DashboardView {
  world: WorldView;
  player: { id: string; displayName: string; role: string };
  character: CharacterView;
  resources: ResourcesView;
  progression: ProgressionView;
  organization: OrganizationView | null;
  businesses: BusinessView[];
  counts: { businesses: number; properties: number; crimesDone: number; arrests: number };
  territory: TerritoryView;
  events: EventView[];
  activity: ActivityView[];
  stats: StatView[];
  chat: ChatView;
  notifications: { unread: number; items: NotificationView[] };
}

/** Mirrors `me_app::world::DashboardState`. */
export type DashboardState =
  | { kind: "needsWorld"; creation: CreationOptions }
  | { kind: "ready"; dashboard: DashboardView; load: LoadInfo };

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

/** Development-only bridge: the Vite dev server runs the real engine binary. */
interface EngineBridgePayload {
  command: "dashboard" | "create_world";
  request?: CreateWorldRequest;
}

async function bridge<T>(payload: EngineBridgePayload): Promise<T> {
  let response: Response;
  try {
    response = await fetch("/__engine", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
  } catch {
    throw new Error(
      "The game engine is not reachable from this page. Run the desktop app, or use the Vite dev server with the engine bridge.",
    );
  }
  const text = await response.text();
  if (!response.ok) {
    throw new Error(text.trim() || "The game engine could not answer the request.");
  }
  return JSON.parse(text) as T;
}

/** One call for the dashboard screen. Returns the live view or creation options. */
export function dashboard(): Promise<DashboardState> {
  if (isTauriRuntime()) {
    return call<DashboardState>("dashboard");
  }
  return bridge<DashboardState>({ command: "dashboard" });
}

/** Create the solo world and first character in one engine call. */
export function createSoloWorld(request: CreateWorldRequest): Promise<DashboardState> {
  if (isTauriRuntime()) {
    return invoke<DashboardState>("create_world", { request });
  }
  return bridge<DashboardState>({ command: "create_world", request });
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
