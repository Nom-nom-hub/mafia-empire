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
  advancedTicks: number;
  offlineCapped: boolean;
  skippedTicks: number;
  catchUpLabel: string | null;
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
  title: string | null;
  xp: number;
  xpForNextRank: number | null;
  level: number;
  xpForNextLevel: number;
  xpProgressBps: number;
  attributePoints: number;
  skillPoints: number;
  reputation: number;
  loyaltyBps: number;
  heat: number;
  wantedLevel: number;
  jailed: boolean;
  jailRemainingDisplay: string | null;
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
  energy: number;
  energyMax: number;
  energyDisplay: string;
  energyRegenDisplay: string;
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
  pendingCents: number;
  pendingDisplay: string;
  canCollect: boolean;
  policeShutdownUntilTick: number | null;
  policeShutdownLabel: string | null;
}

export interface PropertyView {
  id: string;
  defId: string;
  name: string;
  description: string;
  districtName: string;
  ownerLabel: string;
  statusLabel: string;
  incomePerDayCents: number;
  incomePerDayDisplay: string;
  pendingCents: number;
  pendingDisplay: string;
  canCollect: boolean;
  purchaseDisplay: string;
}

export interface RivalView {
  id: string;
  templateId: string;
  name: string;
  crestColor: string;
  temperament: string;
  temperamentLabel: string;
  preferredDistrictTypeLabel: string;
  treasuryCents: number;
  treasuryDisplay: string;
  ownedDistrictIds: string[];
  ownedDistrictNames: string[];
  districtsHeld: number;
  stance: string;
  stanceLabel: string;
  stanceDetail: string;
  pressed: boolean;
  pressedDaysLeft: number;
  claimCadenceLabel: string;
  canPress: boolean;
  pressBlockReason: string | null;
  businessesOwned: number;
  businessTiers: number;
  businessesSummary: string;
  lastRaidTick: number | null;
  lastRaidTimeLabel: string | null;
  lastRaidOutcome: string | null;
  lastRaidOutcomeLabel: string | null;
  lastRaidDistrictName: string | null;
  lastRaidReason: string | null;
  atWar: boolean;
  warState: "peace" | "war" | "truce" | string;
  warStateLabel: string;
  warDeclaredAtTick: number | null;
  warDeclaredTimeLabel: string | null;
  truceDaysLeft: number;
  truceUntilTick: number | null;
  truceCooldownDaysLeft: number;
  tributeCooldownDaysLeft: number;
  incomePenaltyLabel: string | null;
  nextAction: string;
  canDeclareWar: boolean;
  declareWarBlockReason: string | null;
  declareWarCostCents: number;
  declareWarCostDisplay: string;
  canOfferTruce: boolean;
  offerTruceBlockReason: string | null;
  truceGiftCents: number;
  truceGiftDisplay: string;
  truceDays: number;
  canDemandTribute: boolean;
  demandTributeBlockReason: string | null;
  tributeAmountCents: number;
  tributeAmountDisplay: string;
  lastAttackTick: number | null;
  lastAttackTimeLabel: string | null;
  lastAttackOutcome: string | null;
  lastAttackOutcomeLabel: string | null;
  lastAttackDistrictName: string | null;
  lastAttackReason: string | null;
  lastAttackCostDisplay: string | null;
}

export interface GuardOptionView {
  tier: number;
  tierLabel: string;
  defenseBonus: number;
  wageCents: number;
  wageDisplay: string;
  hireCostCents: number;
  hireCostDisplay: string;
}

export interface GuardOfficerView {
  id: string;
  name: string;
  tier: number;
  tierLabel: string;
  defenseBonus: number;
  wageCents: number;
  wageDisplay: string;
  hiredAtTick: number;
  hiredTimeLabel: string;
}

export interface WarRecordView {
  rivalId: string;
  rivalName: string;
  districtId: string;
  districtName: string;
  atTick: number;
  timeLabel: string;
  attacker: "player" | "rival" | "none" | string;
  attackerLabel: string;
  kind: string;
  kindLabel: string;
  outcome: string;
  outcomeLabel: string;
  attackScore: number;
  defenseScore: number;
  costCents: number;
  costDisplay: string;
  reason: string;
}

export interface ExposureView {
  districtId: string;
  districtName: string;
  guards: number;
  maxGuards: number;
  guardWageDisplay: string;
  defenseScore: number;
  riskScore: number;
  riskLevel: string;
  riskLabel: string;
  riskDetail: string;
  topThreatRivalName: string | null;
  canGuard: boolean;
  guardBlockReason: string | null;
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
    districtTypeLabel: string;
    description: string;
    heat: number;
    heatLevel: string;
    heatLabel: string;
    controlBps: number;
    controllerName: string;
    controlledByPlayer: boolean;
    controllerRivalId: string | null;
    controllerCrestColor: string | null;
    claimCostCents: number;
    claimCostDisplay: string;
    cityShareBps: number;
    cityShareDisplay: string;
    opportunityBps: number;
    baseOutputDisplay: string;
    adjacentNames: string[];
    baseOpportunityBps: number;
    adjacencyBonusBps: number;
    adjacentControlledNames: string[];
    adjacencyLabel: string;
    canClaim: boolean;
    claimBlockReason: string | null;
    guards: number;
    maxGuards: number;
    guardWageCents: number;
    guardWageDisplay: string;
    canGuard: boolean;
    guardBlockReason: string | null;
    defenseScore: number;
    defenseBreakdown: string;
    riskLevel: string;
    riskLabel: string;
    riskDetail: string;
    topThreatRivalName: string | null;
    guardOptions: GuardOptionView[];
  }[];
  rivals: RivalView[];
  exposure: ExposureView[];
  warLog: WarRecordView[];
}

export interface ClaimDistrictRequest {
  districtId: string;
}

export interface ClaimDistrictNotice {
  action: string;
  districtId: string;
  districtName: string;
  title: string;
  message: string;
  costCents: number;
  costDisplay: string;
  ledgerTxId: string;
  ledgerMemo: string;
  stateHash: string;
}

export interface ClaimDistrictResult {
  notice: ClaimDistrictNotice;
  dashboard: DashboardView;
}

export interface DistrictDetailRequest {
  districtId: string;
}

export interface DistrictBusinessView {
  defId: string;
  name: string;
  industryLabel: string;
  minRankLabel: string;
  priceDisplay: string;
  ownedHere: boolean;
}

export interface DistrictPropertyView {
  defId: string;
  name: string;
  classLabel: string;
  priceDisplay: string;
  incomeDisplay: string;
  ownedHere: boolean;
}

export interface DistrictHistoryView {
  atTick: number;
  timeLabel: string;
  fromController: string;
  toController: string;
  costDisplay: string;
}

export interface DistrictDetailView {
  district: TerritoryView["districts"][number];
  businesses: DistrictBusinessView[];
  properties: DistrictPropertyView[];
  history: DistrictHistoryView[];
  historySummary: string;
  rivals: RivalView[];
  controllingRival: RivalView | null;
  guardOfficers: GuardOfficerView[];
  guardRosterSummary: string;
}

export interface GuardDistrictRequest {
  districtId: string;
}

export interface GuardDistrictNotice {
  action: string;
  districtId: string;
  districtName: string;
  title: string;
  message: string;
  guards: number;
  maxGuards: number;
  defenseScore: number;
  guardWageCents: number;
  guardWageDisplay: string;
  guardId: string;
  guardName: string;
  tier: number;
  tierLabel: string;
  hireCostCents: number;
  hireCostDisplay: string;
  stateHash: string;
}

export interface GuardDistrictResult {
  notice: GuardDistrictNotice;
  dashboard: DashboardView;
}

export interface HireGuardRequest {
  districtId: string;
  tier?: number | null;
}

export interface DismissGuardRequest {
  guardId: string;
}

export interface DismissGuardNotice {
  action: string;
  guardId: string;
  guardName: string;
  districtId: string;
  districtName: string;
  title: string;
  message: string;
  guards: number;
  maxGuards: number;
  defenseScore: number;
  stateHash: string;
}

export interface DismissGuardResult {
  notice: DismissGuardNotice;
  dashboard: DashboardView;
}

export interface DeclareWarRequest {
  rivalId: string;
}

export interface DeclareWarNotice {
  action: string;
  rivalId: string;
  rivalName: string;
  title: string;
  message: string;
  costCents: number;
  costDisplay: string;
  stateHash: string;
}

export interface DeclareWarResult {
  notice: DeclareWarNotice;
  dashboard: DashboardView;
}

export interface AttackDistrictRequest {
  districtId: string;
}

export interface AttackDistrictNotice {
  action: string;
  districtId: string;
  districtName: string;
  rivalId: string;
  rivalName: string;
  outcome: "repelled" | "softened" | "taken" | string;
  outcomeLabel: string;
  title: string;
  message: string;
  reason: string;
  attackScore: number;
  defenseScore: number;
  costCents: number;
  costDisplay: string;
  stateHash: string;
}

export interface AttackDistrictResult {
  notice: AttackDistrictNotice;
  dashboard: DashboardView;
}

export interface OfferTruceRequest {
  rivalId: string;
}

export interface OfferTruceNotice {
  action: string;
  rivalId: string;
  rivalName: string;
  accepted: boolean;
  title: string;
  message: string;
  reason: string;
  giftCents: number;
  giftDisplay: string;
  truceDaysLeft: number;
  truceUntilTick: number | null;
  cooldownDaysLeft: number;
  stateHash: string;
}

export interface OfferTruceResult {
  notice: OfferTruceNotice;
  dashboard: DashboardView;
}

export interface DemandTributeRequest {
  rivalId: string;
}

export interface DemandTributeNotice {
  action: string;
  rivalId: string;
  rivalName: string;
  accepted: boolean;
  title: string;
  message: string;
  reason: string;
  amountCents: number;
  amountDisplay: string;
  cooldownDaysLeft: number;
  stateHash: string;
}

export interface DemandTributeResult {
  notice: DemandTributeNotice;
  dashboard: DashboardView;
}

export interface PressRivalRequest {
  rivalId: string;
}

export interface PressRivalNotice {
  action: string;
  rivalId: string;
  rivalName: string;
  title: string;
  message: string;
  pressedUntilTick: number;
  pressedDays: number;
  stateHash: string;
}

export interface PressRivalResult {
  notice: PressRivalNotice;
  dashboard: DashboardView;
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
export interface DistrictHeatView {
  districtId: string;
  districtName: string;
  holderName: string;
  controlledByPlayer: boolean;
  heat: number;
  level: string;
  label: string;
  heatLabel: string;
  coolingLabel: string;
  investigationStage: string | null;
  investigationStageLabel: string | null;
  investigationCountdownLabel: string | null;
  nextAction: string;
}

export interface InvestigationView {
  id: string;
  districtId: string;
  districtName: string;
  stage: string;
  stageLabel: string;
  stageIndex: number;
  stages: string[];
  stageEndsTick: number;
  countdownLabel: string;
  stageEndsDayLabel: string;
  startedTimeLabel: string;
  heat: number;
  heatLabel: string;
  officialId: string;
  officialName: string;
  officialTitle: string;
  wantedLevel: number;
  bribeCostCents: number;
  bribeCostDisplay: string;
  canBribe: boolean;
  bribeBlockReason: string | null;
  bribeCooldownDaysLeft: number;
  nextAction: string;
  story: string;
}

export interface PoliceRecordView {
  atTick: number;
  timeLabel: string;
  dayLabel: string;
  districtId: string;
  districtName: string;
  kind: string;
  kindLabel: string;
  title: string;
  message: string;
  outcome: string;
  outcomeLabel: string;
  costCents: number;
  costDisplay: string;
}

export interface PoliceView {
  heat: number;
  wantedLevel: number;
  wantedLabel: string;
  notoriety: number;
  notorietyLabel: string;
  rankName: string;
  rankIndex: number;
  reputation: number;
  jailed: boolean;
  releaseTick: number | null;
  releaseDayLabel: string | null;
  jailRemainingDays: number;
  jailRemainingDisplay: string | null;
  crewRunningActive: boolean;
  crewRunningUntilLabel: string | null;
  crewIncomeShareLabel: string;
  layLowActive: boolean;
  layLowDaysLeft: number;
  layLowUntilLabel: string | null;
  layLowDays: number;
  layLowCooldownDaysLeft: number;
  layLowCostLabel: string;
  canLayLow: boolean;
  layLowBlockReason: string | null;
  lawyerActive: boolean;
  lawyerDaysLeft: number;
  lawyerUntilLabel: string | null;
  lawyerCostCents: number;
  lawyerCostDisplay: string;
  lawyerEffectLabel: string;
  canHireLawyer: boolean;
  hireLawyerBlockReason: string | null;
  bribeCooldownDaysLeft: number;
  lawyerCooldownDaysLeft: number;
  nextAction: string;
  districts: DistrictHeatView[];
  investigations: InvestigationView[];
  log: PoliceRecordView[];
  jailLawyerCostCents: number;
  jailLawyerCostDisplay: string;
  canJailLawyer: boolean;
  jailLawyerBlockReason: string | null;
  jailLawyerCooldownDaysLeft: number;
  fixerCostCents: number;
  fixerCostDisplay: string;
  canPayFixer: boolean;
  fixerBlockReason: string | null;
  fixerCooldownDaysLeft: number;
  orderCrewCostCents: number;
  orderCrewCostDisplay: string;
  canOrderCrew: boolean;
  orderCrewBlockReason: string | null;
  canServeTime: boolean;
  serveTimeBlockReason: string | null;
  serveTimeLabel: string;
}

export interface PoliceDistrictRequest {
  districtId: string;
}

export type PoliceEmptyRequest = Record<string, never>;

export interface PoliceNotice {
  action: string;
  title: string;
  message: string;
  districtId: string | null;
  costCents: number;
  costDisplay: string;
  cooldownDaysLeft: number;
  stateHash: string;
}

export interface PoliceActionResult {
  notice: PoliceNotice;
  dashboard: DashboardView;
}


/* ------------------------------------------------------- Run / end DTOs */
export interface ScorePartView {
  label: string;
  points: number;
  detail: string;
}

export interface KeyNumberView {
  label: string;
  value: string;
}

export interface CelebrationView {
  id: string;
  eyebrow: string;
  title: string;
  narrative: string;
  rewardLabel: string;
  federalLine: string | null;
}

export interface LegacyRunView {
  seed: number;
  result: string;
  resultLabel: string;
  days: number;
  score: number;
  rank: string;
  dateLabel: string;
  endedDay: number;
}

export interface EndView {
  title: string;
  narrative: string;
  score: number;
  rank: string;
  scoreParts: ScorePartView[];
  keyNumbers: KeyNumberView[];
}

export interface MilestoneView {
  id: string;
  order: number;
  title: string;
  detail: string;
  rewardLabel: string;
  completed: boolean;
  completedDay: number | null;
  rewardCents: number;
  rewardReputation: number;
}

export interface RivalRaceEntryView {
  rivalId: string;
  rivalName: string;
  shareBps: number;
  shareDisplay: string;
  holdDays: number;
  daysLeft: number;
  close: boolean;
  statusLabel: string;
}

export interface RunView {
  ended: boolean;
  result: string | null;
  resultLabel: string;
  reason: string | null;
  end: EndView | null;
  cityControl: number;
  cityControlDisplay: string;
  cityTargetBps: number;
  cityTargetDisplay: string;
  holdDays: number;
  holdDaysNeeded: number;
  holdDaysLeft: number;
  progressLine: string;
  stretchControl: number;
  stretchDisplay: string;
  stretchTargetBps: number;
  stretchTargetDisplay: string;
  stretchHoldDays: number;
  stretchHoldDaysNeeded: number;
  stretchDaysLeft: number;
  stretchProgressLine: string;
  bossCityDone: boolean;
  stretchDone: boolean;
  celebration: CelebrationView | null;
  federalTaskForce: boolean;
  federalTaskForceLine: string;
  rivalLeaderId: string | null;
  rivalLeaderName: string;
  rivalLeaderBps: number;
  rivalLeaderDisplay: string;
  rivalLeaderHoldDays: number;
  rivalLeaderDaysLeft: number;
  rivalRaceLine: string;
  rivalNearFinish: boolean;
  rivals: RivalRaceEntryView[];
  collapseActive: boolean;
  collapseLine: string;
  collapseDays: number;
  collapseDaysNeeded: number;
  jailDaysServed: number;
  jailDaysNeeded: number;
  cleanDays: number;
  milestones: MilestoneView[];
  nextMilestones: MilestoneView[];
  legacyRuns: LegacyRunView[];
  bestLegacy: LegacyRunView | null;
  daysTaken: number;
}

export interface NewGameRequest {
  sameSeed?: boolean;
  seed?: number | null;
}

export interface CelebrationRequest {
  milestoneId?: string | null;
}

export interface NextMoveActionView {
  command: string;
  target: string;
  targetKind?: string | null;
}

export interface NextMoveView {
  id: string;
  kind: string;
  title: string;
  detail: string;
  valueLabel: string;
  timeLabel: string;
  ready: boolean;
  costsEnergy: boolean;
  route: string;
  action: NextMoveActionView | null;
}

export interface ReturnHookView {
  id: string;
  kind: string;
  title: string;
  detail: string;
  timeLabel: string;
  ready: boolean;
}

export interface CampaignTrackView {
  id: string;
  branch: string;
  branchLabel: string;
  name: string;
  description: string;
  effectLabel: string;
  costTokens: number;
  costDisplay: string;
  owned: boolean;
  available: boolean;
  requiresLabel: string | null;
  lockReason: string | null;
}

export interface CrewLoyaltyView {
  name: string;
  role: string;
  loyaltyBps: number;
  loyaltyDisplay: string;
  state: string;
  note: string;
}

export interface LoyaltyPanelView {
  overallBps: number;
  overallDisplay: string;
  state: string;
  note: string;
  members: CrewLoyaltyView[];
}

export interface RespectStandingView {
  rivalId: string;
  rivalName: string;
  shareDisplay: string;
  rivalRespect: number;
  standing: string;
}

export interface RespectPanelView {
  respect: number;
  nextGoalLabel: string;
  howTo: string[];
  standing: RespectStandingView[];
}

export interface BuyCampaignPerkRequest {
  perkId: string;
}

export interface CampaignPerkNotice {
  action: string;
  perkId: string;
  title: string;
  message: string;
  costTokens: number;
  tokensLeft: number;
  stateHash: string;
}

export interface CampaignPerkResult {
  notice: CampaignPerkNotice;
  dashboard: DashboardView;
}

export interface DashboardView {
  world: WorldView;
  player: { id: string; displayName: string; role: string };
  character: CharacterView;
  resources: ResourcesView;
  progression: ProgressionView;
  organization: OrganizationView | null;
  businesses: BusinessView[];
  properties: PropertyView[];
  counts: { businesses: number; properties: number; crimesDone: number; arrests: number };
  territory: TerritoryView;
  police: PoliceView;
  run: RunView;
  events: EventView[];
  activity: ActivityView[];
  stats: StatView[];
  chat: ChatView;
  notifications: { unread: number; items: NotificationView[] };
  nextMoves: NextMoveView[];
  returnHooks: ReturnHookView[];
  campaignTracks: CampaignTrackView[];
  loyaltyPanel: LoyaltyPanelView;
  respectPanel: RespectPanelView;
}

/** Mirrors `me_app::world::DashboardState`. */
export type DashboardState =
  | { kind: "needsWorld"; creation: CreationOptions }
  | { kind: "ready"; dashboard: DashboardView; load: LoadInfo };

/* ------------------------------------------------------- Start a Job DTOs */

export interface DistrictOptionView {
  id: string;
  name: string;
  selected: boolean;
}

export interface RequirementView {
  key: string;
  label: string;
  met: boolean;
}

export interface JobView {
  defId: string;
  name: string;
  description: string;
  categoryLabel: string;
  tier: number;
  tierLabel: string;
  primaryAttributeLabel: string;
  difficulty: number;
  successChanceBps: number;
  successDisplay: string;
  arrestRiskBps: number;
  riskLabel: string;
  riskLevel: string;
  payoutMinDisplay: string;
  payoutMaxDisplay: string;
  payoutRangeDisplay: string;
  costCents: number;
  costDisplay: string | null;
  heatGain: number;
  xpReward: number;
  cooldownDisplay: string;
  cooldownTicks: number;
  energyCost: number;
  payoutMinCents: number;
  payoutMaxCents: number;
  dailyContract: boolean;
  crewRequired: number;
  districts: DistrictOptionView[];
  requirements: RequirementView[];
  available: boolean;
  unavailableReason: string | null;
}

export interface JobLogView {
  id: number;
  crimeId: string;
  title: string;
  success: boolean;
  arrested: boolean;
  head: string;
  cashDeltaDisplay: string;
  timeLabel: string;
}

export interface JobsView {
  jobs: JobView[];
  availableCount: number;
  lockedCount: number;
  summary: string;
  recent: JobLogView[];
  jailNotice: string | null;
  layLowNotice?: string | null;
  cashDisplay: string;
  heat: number;
  wantedLevel: number;
  energy: number;
  energyMax: number;
  energyDisplay: string;
}

/** Mirrors `me_app::jobs::JobsScreen`. */
export type JobsScreen =
  | { kind: "needsWorld" }
  | { kind: "ready"; dashboard: DashboardView; load: LoadInfo; jobs: JobsView };

export interface StartJobRequest {
  crimeId: string;
  districtId?: string | null;
}

export interface JobOutcomeView {
  crimeId: string;
  title: string;
  districtName: string;
  success: boolean;
  arrested: boolean;
  result: "success" | "failed" | "arrested";
  headline: string;
  detail: string;
  cashDeltaCents: number;
  cashDeltaDisplay: string;
  cashBeforeDisplay: string;
  cashAfterDisplay: string;
  rewardCents: number;
  costCents: number;
  ledgerTxId: string | null;
  ledgerMemo: string | null;
  roll: number;
  chanceBps: number;
  heatAdded: number;
  heatAfter: number;
  energyCost: number;
  energyAfter: number;
  wantedLevelAfter: number;
  xpGained: number;
  xpAfter: number;
  rankAfter: string;
  rankUp: string | null;
  jailedUntilTick: number | null;
  jailDisplay: string | null;
  notificationTitle: string | null;
  stateHash: string;
}

export interface JobRunView {
  outcome: JobOutcomeView;
  dashboard: DashboardView;
  load: LoadInfo;
  jobs: JobsView;
}

/* -------------------------------------------------- Manage Business DTOs */

export interface BusinessManageView {
  id: string;
  defId: string;
  name: string;
  description: string;
  districtName: string;
  ownerLabel: string;
  tier: number;
  status: string;
  statusLabel: string;
  active: boolean;
  thumbnailId: string;
  incomePerDayCents: number;
  incomePerDayDisplay: string;
  incomePerHourDisplay: string;
  purchaseDisplay: string;
  pendingCents: number;
  pendingDisplay: string;
  canCollect: boolean;
  collectLabel: string;
  destinationLabel: string;
  nextIncomeDisplay: string;
  staff: number;
  requiredStaff: number;
  maxStaff: number;
  staffDisplay: string;
  understaffed: boolean;
  statusDetail: string;
  payrollDisplay: string;
  roles: BusinessRoleView[];
  nextTier: number | null;
  tierMultiplierDisplay: string;
  upgradeCostCents: number | null;
  upgradeCostDisplay: string | null;
  canUpgrade: boolean;
  upgradeLabel: string;
  upgradeBlockedReason: string | null;
  saleValueCents: number;
  saleValueDisplay: string;
  canSell: boolean;
  sellLabel: string;
  sellBlockedReason: string | null;
  canClose: boolean;
  closeLabel: string;
  closeBlockedReason: string | null;
}

export interface BusinessRoleView {
  roleId: string;
  name: string;
  description: string;
  effectDisplay: string;
  wageCentsPerDay: number;
  wageDisplay: string;
  staff: number;
  maxStaff: number;
  signingFeeCents: number;
  signingFeeDisplay: string;
  canHire: boolean;
  hireLabel: string;
  blockedReason: string | null;
}

export interface BusinessListingView {
  defId: string;
  name: string;
  description: string;
  industryLabel: string;
  priceCents: number;
  priceDisplay: string;
  incomePerDayCents: number;
  incomePerDayDisplay: string;
  fullStaff: number;
  staffNote: string;
  districtTypesLabel: string;
  districts: { id: string; name: string; selected: boolean }[];
  requirements: RequirementView[];
  available: boolean;
  unavailableReason: string | null;
  ownedCount: number;
  buyLabel: string;
}

export interface PropertyManageView {
  id: string;
  defId: string;
  name: string;
  description: string;
  districtName: string;
  ownerLabel: string;
  statusLabel: string;
  incomePerDayCents: number;
  incomePerDayDisplay: string;
  pendingCents: number;
  pendingDisplay: string;
  canCollect: boolean;
  collectLabel: string;
  destinationLabel: string;
  purchaseDisplay: string;
  leased: boolean;
  leaseRentCentsPerDay: number;
  leaseRentDisplay: string;
  leaseDetail: string;
  saleValueCents: number;
  saleValueDisplay: string;
  canSell: boolean;
  sellLabel: string;
  sellBlockedReason: string | null;
  canLease: boolean;
  leaseLabel: string;
  leaseBlockedReason: string | null;
  canEndLease: boolean;
  endLeaseLabel: string;
}

/** Mirrors `me_app::businesses::BusinessesScreen`. */
export type BusinessesScreen =
  | { kind: "needsWorld" }
  | {
      kind: "ready";
      dashboard: DashboardView;
      load: LoadInfo;
      businesses: BusinessManageView[];
      properties: PropertyManageView[];
      market: BusinessListingView[];
      summary: string;
      totalPendingDisplay: string;
      marketSummary: string;
    };

export interface CollectIncomeRequest {
  targetKind: "business" | "property";
  targetId: string;
}

export interface CollectNotice {
  targetId: string;
  targetName: string;
  title: string;
  message: string;
  collectedCents: number;
  collectedDisplay: string;
  destinationLabel: string;
  ledgerTxId: string;
  ledgerMemo: string;
  stateHash: string;
}

export interface CollectResult {
  notice: CollectNotice;
  screen: BusinessesScreen;
}

export interface BuyBusinessRequest {
  businessDefId: string;
  districtId?: string | null;
}

export interface StaffBusinessRequest {
  businessId: string;
  roleId: string;
}

export interface UpgradeBusinessRequest {
  businessId: string;
}

export interface BusinessIdRequest {
  businessId: string;
}

export interface BusinessNotice {
  action: string;
  businessId: string;
  title: string;
  message: string;
  amountDisplay: string | null;
  ledgerTxId: string | null;
  ledgerMemo: string | null;
  stateHash: string;
}

export interface BusinessActionResult {
  notice: BusinessNotice;
  screen: BusinessesScreen;
}

// ---------------------------------------------------------------------------
// Crew: skills and helper roster
// ---------------------------------------------------------------------------

export interface SkillCardView {
  id: string;
  name: string;
  description: string;
  treeLabel: string;
  rank: number;
  maxRank: number;
  rankPips: boolean[];
  bonusPerRankDisplay: string;
  bonusNowDisplay: string;
  unlockRankLabel: string;
  usedBy: string[];
  nextRank: number | null;
  trainCostDisplay: string | null;
  canTrain: boolean;
  trainLabel: string;
  blockedReason: string | null;
}

export interface HelperDefView {
  id: string;
  role: string;
  description: string;
  skillName: string;
  hireCostDisplay: string;
  wageDisplay: string;
  canHire: boolean;
  hireLabel: string;
  blockedReason: string | null;
}

export interface HelperView {
  id: string;
  name: string;
  role: string;
  skillId: string;
  skillName: string;
  skillRank: number;
  maxRank: number;
  rankPips: boolean[];
  bonusDisplay: string;
  wageCentsPerDay: number;
  wageDisplay: string;
  trainingTicks: number;
  trainingNeeded: number;
  trainingProgressBps: number;
  trainingDisplay: string;
  assignedCrime: string | null;
  assignedLabel: string | null;
  nextRank: number | null;
  trainCostDisplay: string | null;
  canTrain: boolean;
  trainLabel: string;
  blockedReason: string | null;
}

export interface AssignmentOptionView {
  crimeId: string;
  name: string;
  helpersNeeded: number;
  helperSlots: number;
  assignedCount: number;
  assignedNames: string[];
  openSlots: number;
}

export interface CrewView {
  skills: SkillCardView[];
  helpers: HelperView[];
  recruit: HelperDefView[];
  assignments: AssignmentOptionView[];
  summary: string;
  helperCount: number;
  assignedCount: number;
  walletDisplay: string;
  dailyWagesCents: number;
  dailyWagesDisplay: string;
  trainNote: string;
}

/** Mirrors `me_app::crew::CrewScreen`. */
export type CrewScreen =
  | { kind: "needsWorld" }
  | { kind: "ready"; dashboard: DashboardView; load: LoadInfo; crew: CrewView };

export interface CrewNotice {
  action: string;
  title: string;
  message: string;
  amountDisplay: string | null;
  ledgerTxId: string | null;
  ledgerMemo: string | null;
  stateHash: string;
}

export interface CrewActionResult {
  notice: CrewNotice;
  screen: CrewScreen;
}

export interface HireHelperRequest {
  helperDefId: string;
}

export interface TrainSkillRequest {
  skillId: string;
}

export interface TrainHelperRequest {
  helperId: string;
}

export interface AssignHelperRequest {
  helperId: string;
  crimeId: string | null;
}

export interface DismissHelperRequest {
  helperId: string;
}

// ---------------------------------------------------------------------------
// Properties: market, purchase and owned list
// ---------------------------------------------------------------------------

export interface PropertyListingView {
  defId: string;
  name: string;
  description: string;
  classLabel: string;
  priceCents: number;
  priceDisplay: string;
  incomePerDayCents: number;
  incomePerDayDisplay: string;
  incomePerHourDisplay: string;
  paysIncome: boolean;
  districtTypesLabel: string;
  districts: { id: string; name: string; selected: boolean }[];
  requirements: RequirementView[];
  available: boolean;
  unavailableReason: string | null;
  ownedCount: number;
  buyLabel: string;
}

/** Mirrors `me_app::properties::PropertiesScreen`. */
export type PropertiesScreen =
  | { kind: "needsWorld" }
  | {
      kind: "ready";
      dashboard: DashboardView;
      load: LoadInfo;
      market: PropertyListingView[];
      owned: PropertyManageView[];
      summary: string;
      totalPendingDisplay: string;
      marketSummary: string;
    };

export interface BuyPropertyRequest {
  propertyDefId: string;
  districtId?: string | null;
}

export interface PropertyPurchaseNotice {
  propertyId: string;
  defId: string;
  name: string;
  districtName: string;
  title: string;
  message: string;
  priceCents: number;
  priceDisplay: string;
  incomePerDayDisplay: string;
  ledgerTxId: string;
  ledgerMemo: string;
  stateHash: string;
}

export interface BuyPropertyResult {
  notice: PropertyPurchaseNotice;
  screen: PropertiesScreen;
}

export interface PropertyActionRequest {
  propertyId: string;
}

export interface PropertyActionNotice {
  action: string;
  propertyId: string;
  title: string;
  message: string;
  amountDisplay: string | null;
  ledgerTxId: string | null;
  ledgerMemo: string | null;
  stateHash: string;
}

export interface PropertyActionResult {
  notice: PropertyActionNotice;
  screen: PropertiesScreen;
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

/** Development-only bridge: the Vite dev server runs the real engine binary. */
type EngineCommand =
  | "dashboard"
  | "create_world"
  | "jobs"
  | "start_job"
  | "businesses"
  | "collect_income"
  | "buy_campaign_perk"
  | "buy_business"
  | "staff_business"
  | "upgrade_business"
  | "sell_business"
  | "close_business"
  | "crew"
  | "hire_helper"
  | "train_skill"
  | "train_helper"
  | "assign_helper"
  | "dismiss_helper"
  | "properties"
  | "buy_property"
  | "sell_property"
  | "lease_property"
  | "end_property_lease"
  | "claim_district"
  | "district_detail"
  | "guard_district"
  | "press_rival"
  | "hire_guard"
  | "dismiss_guard"
  | "declare_war"
  | "attack_district"
  | "offer_truce"
  | "demand_tribute"
  | "bribe_official"
  | "lay_low"
  | "hire_lawyer"
  | "jail_lawyer"
  | "pay_fixer"
  | "order_crew"
  | "serve_jail_day"
  | "new_game"
  | "acknowledge_celebration";

interface EngineBridgePayload {
  command: EngineCommand;
  request?:
    | CreateWorldRequest
    | StartJobRequest
    | CollectIncomeRequest
    | BuyCampaignPerkRequest
    | BuyBusinessRequest
    | StaffBusinessRequest
    | UpgradeBusinessRequest
    | BusinessIdRequest
    | HireHelperRequest
    | TrainSkillRequest
    | TrainHelperRequest
    | AssignHelperRequest
    | DismissHelperRequest
    | BuyPropertyRequest
    | PropertyActionRequest
    | ClaimDistrictRequest
    | DistrictDetailRequest
    | GuardDistrictRequest
    | PressRivalRequest
    | HireGuardRequest
    | DismissGuardRequest
    | DeclareWarRequest
    | AttackDistrictRequest
    | OfferTruceRequest
    | DemandTributeRequest
    | PoliceDistrictRequest
    | PoliceEmptyRequest
    | NewGameRequest
    | CelebrationRequest;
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

/** Start a fresh run after an ended one; the legacy record carries over. */
export function newGame(request: NewGameRequest = {}): Promise<DashboardState> {
  if (isTauriRuntime()) {
    return invoke<DashboardState>("new_game", { request });
  }
  return bridge<DashboardState>({ command: "new_game", request });
}

/** Close a full-screen milestone celebration card. Play continues. */
export function acknowledgeCelebration(
  request: CelebrationRequest = {},
): Promise<DashboardState> {
  if (isTauriRuntime()) {
    return invoke<DashboardState>("acknowledge_celebration", { request });
  }
  return bridge<DashboardState>({ command: "acknowledge_celebration", request });
}

/** Start a Job screen: real catalogue, job log and the fresh dashboard. */
export function jobs(): Promise<JobsScreen> {
  if (isTauriRuntime()) {
    return call<JobsScreen>("jobs");
  }
  return bridge<JobsScreen>({ command: "jobs" });
}

/** Start one job through the engine and return the real outcome. */
export function startJob(request: StartJobRequest): Promise<JobRunView> {
  if (isTauriRuntime()) {
    return invoke<JobRunView>("start_job", { request });
  }
  return bridge<JobRunView>({ command: "start_job", request });
}

/** Manage Business screen: owned businesses, properties and pending income. */
export function businesses(): Promise<BusinessesScreen> {
  if (isTauriRuntime()) {
    return call<BusinessesScreen>("businesses");
  }
  return bridge<BusinessesScreen>({ command: "businesses" });
}

/** Collect pending income through the ledger. */
export function collectIncome(request: CollectIncomeRequest): Promise<CollectResult> {
  if (isTauriRuntime()) {
    return invoke<CollectResult>("collect_income", { request });
  }
  return bridge<CollectResult>({ command: "collect_income", request });
}

/** Buy one Campaign Track perk with earned Empire Tokens. */
export function buyCampaignPerk(request: BuyCampaignPerkRequest): Promise<CampaignPerkResult> {
  if (isTauriRuntime()) {
    return invoke<CampaignPerkResult>("buy_campaign_perk", { request });
  }
  return bridge<CampaignPerkResult>({ command: "buy_campaign_perk", request });
}

/** Buy one business through the ledger. */
export function buyBusiness(request: BuyBusinessRequest): Promise<BusinessActionResult> {
  if (isTauriRuntime()) {
    return invoke<BusinessActionResult>("buy_business", { request });
  }
  return bridge<BusinessActionResult>({ command: "buy_business", request });
}

/** Hire one staff member for a business through the ledger. */
export function staffBusiness(request: StaffBusinessRequest): Promise<BusinessActionResult> {
  if (isTauriRuntime()) {
    return invoke<BusinessActionResult>("staff_business", { request });
  }
  return bridge<BusinessActionResult>({ command: "staff_business", request });
}

/** Upgrade one business to the next tier through the ledger. */
export function upgradeBusiness(request: UpgradeBusinessRequest): Promise<BusinessActionResult> {
  if (isTauriRuntime()) {
    return invoke<BusinessActionResult>("upgrade_business", { request });
  }
  return bridge<BusinessActionResult>({ command: "upgrade_business", request });
}

/** Sell one business at engine fair value and sweep pending income to the owner. */
export function sellBusiness(request: BusinessIdRequest): Promise<BusinessActionResult> {
  if (isTauriRuntime()) {
    return invoke<BusinessActionResult>("sell_business", { request });
  }
  return bridge<BusinessActionResult>({ command: "sell_business", request });
}

/** Close one business: remove it and sweep pending income, with no sale payout. */
export function closeBusiness(request: BusinessIdRequest): Promise<BusinessActionResult> {
  if (isTauriRuntime()) {
    return invoke<BusinessActionResult>("close_business", { request });
  }
  return bridge<BusinessActionResult>({ command: "close_business", request });
}

/** Crew screen: helper roster, character skills and job assignments. */
export function crew(): Promise<CrewScreen> {
  if (isTauriRuntime()) {
    return call<CrewScreen>("crew");
  }
  return bridge<CrewScreen>({ command: "crew" });
}

/** Hire one helper through the ledger. */
export function hireHelper(request: HireHelperRequest): Promise<CrewActionResult> {
  if (isTauriRuntime()) {
    return invoke<CrewActionResult>("hire_helper", { request });
  }
  return bridge<CrewActionResult>({ command: "hire_helper", request });
}

/** Train one rank of a character skill through the ledger. */
export function trainSkill(request: TrainSkillRequest): Promise<CrewActionResult> {
  if (isTauriRuntime()) {
    return invoke<CrewActionResult>("train_skill", { request });
  }
  return bridge<CrewActionResult>({ command: "train_skill", request });
}

/** Train one helper skill rank at once through the ledger. */
export function trainHelper(request: TrainHelperRequest): Promise<CrewActionResult> {
  if (isTauriRuntime()) {
    return invoke<CrewActionResult>("train_helper", { request });
  }
  return bridge<CrewActionResult>({ command: "train_helper", request });
}

/** Assign a helper to a job, or take the helper off the job. */
export function assignHelper(request: AssignHelperRequest): Promise<CrewActionResult> {
  if (isTauriRuntime()) {
    return invoke<CrewActionResult>("assign_helper", { request });
  }
  return bridge<CrewActionResult>({ command: "assign_helper", request });
}

/** Dismiss one helper; the daily wage stops. */
export function dismissHelper(request: DismissHelperRequest): Promise<CrewActionResult> {
  if (isTauriRuntime()) {
    return invoke<CrewActionResult>("dismiss_helper", { request });
  }
  return bridge<CrewActionResult>({ command: "dismiss_helper", request });
}

/** Properties screen: the property market, owned properties and pending income. */
export function properties(): Promise<PropertiesScreen> {
  if (isTauriRuntime()) {
    return call<PropertiesScreen>("properties");
  }
  return bridge<PropertiesScreen>({ command: "properties" });
}

/** Buy one property through the ledger. */
export function buyProperty(request: BuyPropertyRequest): Promise<BuyPropertyResult> {
  if (isTauriRuntime()) {
    return invoke<BuyPropertyResult>("buy_property", { request });
  }
  return bridge<BuyPropertyResult>({ command: "buy_property", request });
}

/** Sell one owned property at engine fair value. Refused while leased. */
export function sellProperty(request: PropertyActionRequest): Promise<PropertyActionResult> {
  if (isTauriRuntime()) {
    return invoke<PropertyActionResult>("sell_property", { request });
  }
  return bridge<PropertyActionResult>({ command: "sell_property", request });
}

/** Lease one owned property for 7 days; rent posts at each day boundary. */
export function leaseProperty(request: PropertyActionRequest): Promise<PropertyActionResult> {
  if (isTauriRuntime()) {
    return invoke<PropertyActionResult>("lease_property", { request });
  }
  return bridge<PropertyActionResult>({ command: "lease_property", request });
}

/** End an active property lease early. */
export function endPropertyLease(request: PropertyActionRequest): Promise<PropertyActionResult> {
  if (isTauriRuntime()) {
    return invoke<PropertyActionResult>("end_property_lease", { request });
  }
  return bridge<PropertyActionResult>({ command: "end_property_lease", request });
}

/** Claim one district for the player crew through the ledger. */
export function claimDistrict(request: ClaimDistrictRequest): Promise<ClaimDistrictResult> {
  if (isTauriRuntime()) {
    return invoke<ClaimDistrictResult>("claim_district", { request });
  }
  return bridge<ClaimDistrictResult>({ command: "claim_district", request });
}

/** District detail: local businesses, properties, adjacency bonus and history. */
export function districtDetail(request: DistrictDetailRequest): Promise<DistrictDetailView> {
  if (isTauriRuntime()) {
    return invoke<DistrictDetailView>("district_detail", { request });
  }
  return bridge<DistrictDetailView>({ command: "district_detail", request });
}

/** Press one rival crew: raises hostility and claim priority for a few days. */
export function guardDistrict(request: GuardDistrictRequest): Promise<GuardDistrictResult> {
  if (isTauriRuntime()) {
    return invoke<GuardDistrictResult>("guard_district", { request });
  }
  return bridge<GuardDistrictResult>({ command: "guard_district", request });
}

export function pressRival(request: PressRivalRequest): Promise<PressRivalResult> {
  if (isTauriRuntime()) {
    return invoke<PressRivalResult>("press_rival", { request });
  }
  return bridge<PressRivalResult>({ command: "press_rival", request });
}

export function hireGuard(request: HireGuardRequest): Promise<GuardDistrictResult> {
  if (isTauriRuntime()) {
    return invoke<GuardDistrictResult>("hire_guard", { request });
  }
  return bridge<GuardDistrictResult>({ command: "hire_guard", request });
}

export function dismissGuard(request: DismissGuardRequest): Promise<DismissGuardResult> {
  if (isTauriRuntime()) {
    return invoke<DismissGuardResult>("dismiss_guard", { request });
  }
  return bridge<DismissGuardResult>({ command: "dismiss_guard", request });
}

export function declareWar(request: DeclareWarRequest): Promise<DeclareWarResult> {
  if (isTauriRuntime()) {
    return invoke<DeclareWarResult>("declare_war", { request });
  }
  return bridge<DeclareWarResult>({ command: "declare_war", request });
}

export function attackDistrict(request: AttackDistrictRequest): Promise<AttackDistrictResult> {
  if (isTauriRuntime()) {
    return invoke<AttackDistrictResult>("attack_district", { request });
  }
  return bridge<AttackDistrictResult>({ command: "attack_district", request });
}

export function offerTruce(request: OfferTruceRequest): Promise<OfferTruceResult> {
  if (isTauriRuntime()) {
    return invoke<OfferTruceResult>("offer_truce", { request });
  }
  return bridge<OfferTruceResult>({ command: "offer_truce", request });
}

export function demandTribute(request: DemandTributeRequest): Promise<DemandTributeResult> {
  if (isTauriRuntime()) {
    return invoke<DemandTributeResult>("demand_tribute", { request });
  }
  return bridge<DemandTributeResult>({ command: "demand_tribute", request });
}

export function bribeOfficial(request: PoliceDistrictRequest): Promise<PoliceActionResult> {
  if (isTauriRuntime()) {
    return invoke<PoliceActionResult>("bribe_official", { request });
  }
  return bridge<PoliceActionResult>({ command: "bribe_official", request });
}

async function policeEmpty(command: "lay_low" | "hire_lawyer" | "jail_lawyer" | "pay_fixer" | "order_crew" | "serve_jail_day"): Promise<PoliceActionResult> {
  const request: PoliceEmptyRequest = {};
  if (isTauriRuntime()) {
    return invoke<PoliceActionResult>(command, { request });
  }
  return bridge<PoliceActionResult>({ command, request });
}

export function layLow(_request: PoliceEmptyRequest): Promise<PoliceActionResult> {
  void _request;
  return policeEmpty("lay_low");
}

export function hireLawyer(_request: PoliceEmptyRequest): Promise<PoliceActionResult> {
  void _request;
  return policeEmpty("hire_lawyer");
}

export function jailLawyer(_request: PoliceEmptyRequest): Promise<PoliceActionResult> {
  void _request;
  return policeEmpty("jail_lawyer");
}

export function payFixer(_request: PoliceEmptyRequest): Promise<PoliceActionResult> {
  void _request;
  return policeEmpty("pay_fixer");
}

export function orderCrew(_request: PoliceEmptyRequest): Promise<PoliceActionResult> {
  void _request;
  return policeEmpty("order_crew");
}

export function serveJailDay(_request: PoliceEmptyRequest): Promise<PoliceActionResult> {
  void _request;
  return policeEmpty("serve_jail_day");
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
