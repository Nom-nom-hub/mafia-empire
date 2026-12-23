# Game Design Document — MAFIA EMPIRE

Status: Stage 1 baseline. Numbers here are design targets, not implemented
content. Final balance is set in Phase 6 with simulation reports.

## 1. Fantasy and pillars

You are a nobody in a corrupt city. By cunning, violence, money and
connections you build a criminal empire that owns businesses, property,
politicians, police and districts. You never walk anywhere. You command from a
strategic interface: a desk, a city map, a ledger and a war room.

| Pillar | What it means in play |
| --- | --- |
| Empire, not avatar | Decisions are about organizations, assets, territory and leverage |
| Real choices with a cost | Crime raises heat, war costs money and lives, politics costs favours, expansion needs staff and upkeep |
| The city reacts | Police investigate, rivals expand, politicians change policy, prices move |
| Trust is social | Reputation, diplomacy, alliances and betrayal between real players and AI organizations |
| Information is power | Intelligence operations, market pricing, scouting, district data, election forecasts |
| Mouse-first clarity | Dense but readable screens; every number has a source and a consequence |

## 2. Game modes

| Mode | Players | Authority | Notes |
| --- | --- | --- | --- |
| Solo | 1 human + several AI organizations | Local app | Fully offline after install. Full game, full content, no network needed |
| Friends / Private | 2+ humans, optional AI orgs | Host player | Invite by code/multiaddr (or LAN discovery) + password. Host can pause, kick, ban, save |
| Public Community | Open, optional password | Community host | Announced on the world directory; anyone with a compatible version can join |

A world never pretends to run without a host. The UI always shows the world
status: live, paused (no host online), reconnecting, resuming.

## 3. Core loop

1. **Plan** — pick a crime, business move, property, political action or war.
2. **Commit** — spend energy, cash, crew, items or influence.
3. **Resolve** — the world tick resolves operations, income, police, rivals, events.
4. **Read** — reports, ledger and notifications show what happened and why.
5. **Grow** — XP, rank, skills, reputation, assets, territory, organization.

Short loop (seconds to minutes): street crimes, market flips, collections.
Medium loop (hours): business cycles, property income, investigations, wars.
Long loop (days to weeks): rank 11 Don, city control, organization dominance,
season standings.

## 4. Time

- UTC everywhere in the engine. Local time only on screen.
- 1 world tick = 60 seconds. Ticks run while the world is live.
- Operations have a duration in ticks. Income pays per interval (hourly, daily,
  weekly in world time). Cooldowns gate repeats. Energy and health recover on
  timers.
- Offline catch-up (Solo): on launch the world advances by the real time that
  passed, capped at **8 hours** (480 ticks). The player sees a "while you were
  away" report. More than 8 hours away gives no extra progress.
- Clock rollback or clock jump: see ARCHITECTURE section 5. Never a reward for
  moving the clock.
- Daily and weekly activities use world-time day boundaries (UTC 00:00). Seasons
  are 8-week world-time periods with a frozen scoreboard and cosmetic titles.
- Multiplayer: the host tick is the only clock. If the world pauses, it resumes
  from where it stopped, not from wall time.

## 5. Character

A player has one character per world.

### 5.1 Attributes (9)

| Attribute | Primary use |
| --- | --- |
| Strength | Assault, extortion, protection, war melee |
| Agility | Getaways, stealth, burglary, evasion of arrest |
| Endurance | Health pool, recovery, resisting injury and interrogation |
| Intellect | Fraud, corporate crime, planning, disarming evidence |
| Cunning | Deception, intelligence ops, counter-surveillance, reducing heat |
| Charisma | Recruitment, negotiation, diplomacy, politics |
| Connections | Black-market access, informants, rare offers, crew quality |
| Nerve | High-risk operations, combat morale, resisting intimidation |
| Streetwise | Crime success in street and organized crime, spotting opportunities, police evasion |

- Each attribute starts at 1–5 based on a chosen background and grows to 100.
- Attribute checks use the value plus skill and item modifiers against a
  content-defined difficulty. No hidden dice: the Crime Details screen shows the
  exact success chance before commit.

### 5.2 XP, levels, ranks

- XP comes from completed operations, business milestones, wars, politics,
  achievements and events. Failure gives small XP so a bad run is not a dead end.
- Level = character growth (unlocks attributes and skill points). Rank =
  criminal standing (unlocks permissions and opportunities).
- **11 criminal ranks:** Civilian → Associate → Runner → Enforcer → Collector
  → Capo → Lieutenant → Underboss → Consigliere → Boss → Don.
- Rank gates: crime tiers, business classes, property classes, crew size,
  organization creation, diplomacy actions, war declaration, political office,
  market limits. The full permission matrix is in `me-core::ranks` and shown
  in the Criminal Career screen.

### 5.3 Skills

- 24 skills in 4 trees: **Muscle** (6), **Shadow** (6), **Money** (6),
  **Power** (6). Open 3 trees at start; the fourth unlocks at Capo.
- Each skill has 5 ranks. A skill point is earned per character level.
- Skills modify checks, costs, time, heat, income and limits. Every skill must
  change at least one number in the engine (checked by tests).

### 5.4 Record, achievements, profile

- Lifetime record: crimes by category, success rate, money earned, wars won,
  districts controlled, time served, betrayals, elections won.
- 56 achievements in categories: crime, wealth, empire, war, politics, police,
  social, collection. Achievements pay XP and sometimes items; no pay-to-win.
- Profile: portrait (bundled set + emblem), rank insignia, title, stats, org
  affiliation, public record. Other players see the public part only.

## 6. Crime operations

Data-driven catalogue of **110 operations** across 10 categories. Each
definition contains: id, name, category, description, tier, rank requirement,
attribute/skill checks, item requirements, energy cost, cash cost, duration
(ticks), cooldown, base success chance and a deterministic chance formula
modifier, risk level, reward ranges (cash, items, XP, reputation, respect),
discoveries (intel, blueprints, contacts), failure consequences (injury,
arrest chance, heat, fine, item loss, reputation loss), location constraints
(city/district type), solo or group (crew size, role requirements), heat
effect, police evidence generated, and flags (loud, quiet, violent, digital).

| Category | Count | Flavor |
| --- | --- | --- |
| Street crime | 14 | Pickpocket, mugging, protection shakedown, car theft |
| Theft | 12 | Cargo theft, jewel theft, art theft, truck hijack |
| Burglary | 10 | Homes, warehouses, banks, vault jobs |
| Smuggling | 12 | Contraband routes, border runs, port smuggling |
| Fraud | 12 | Card fraud, insurance fraud, romance scam, pump-and-dump |
| Extortion | 10 | Business protection, union pressure, debt collection |
| Organized operations | 12 | Crew heists, casino jobs, armored convoy, prison break |
| High-risk contracts | 8 | Contracts from AI or player fixers; failure is costly |
| Intelligence | 10 | Tail a target, bug a office, scout a district, find a mole |
| Corporate crime | 10 | Embezzlement, insider trading, shell companies, hostile takeover |

Crew: group operations need a crew. A crew has a leader, role slots (muscle,
driver, lookout, hacker, face, inside man) and each member contributes
attributes, skills and gear. The leader sees the combined success chance.
Failure consequences apply to the leader and in part to members.

Discoveries: intel items unlock new crimes or improve chances; blueprints
unlock upgrades; contacts unlock businesses, vehicles or political access.
Discoveries are permanent per world and tracked per character.

## 7. Businesses

**Target: 32 business types across 8 industries.** Each has: id, name,
industry, rank requirement, purchase cost, location requirements (city and
district traits), capacity, staff roles and wages, base revenue per interval,
upkeep, reputation effect, heat/risk profile, upgrade tiers (4), status
(operating, understaffed, raided, closed, for sale), and district bonuses.

| Industry | Types | Examples |
| --- | --- | --- |
| Hospitality | 5 | Bar, nightclub, restaurant, hotel, casino |
| Retail | 4 | Pawn shop, car dealership, luxury boutique, electronics store |
| Logistics | 4 | Trucking firm, warehouse operation, port front, courier service |
| Construction | 4 | Construction company, demolition firm, real estate front, scrap yard |
| Finance | 4 | Payday lender, check cashing, investment front, insurance office |
| Services | 4 | Security firm, private club, law office front, cleaning company |
| Manufacturing | 4 | Printing shop, garment factory, food processing, armory front |
| Illicit fronts | 3 | Chop shop, gambling den, contraband depot |

> Note: the brief lists "12 business types" in the systems summary and
> "30+ business types" in the content targets. The larger target wins: 32
> types. If Teck wants a smaller catalogue, this is the one place to cut.

Business loop: buy → staff → stock/upgrade → income per interval → maintenance
and wages deducted → risk of raid or rival attack → upgrade or sell.
Understaffed or unpaid businesses lose output and eventually shut down.

## 8. Properties

**Target: 54 property types across 9 classes.** Each has: id, name, class,
tier, rank requirement, purchase cost, location (city, district traits),
capacity (storage, garage slots, crew bunks, office slots), upgrade tiers (3–5),
upkeep, income if any, district bonus, risk (seizure chance, target value) and
valuation rule.

| Class | Types | Purpose |
| --- | --- | --- |
| Apartments | 6 | Starting homes, small storage, low upkeep |
| Houses | 6 | Larger storage, crew bunks, safer from raids |
| Mansions | 4 | Prestige, political hosting, high upkeep, high seizure risk |
| Safehouses | 8 | Reduce heat faster, hide assets, plan operations, resist search |
| Warehouses | 8 | Contraband storage, logistics bonuses, smuggling capacity |
| Offices | 6 | Corporate crime, legitimate business administration, shell companies |
| Commercial | 6 | Storefronts with income, business slots |
| Nightclubs | 4 | Hospitality income, influence, reputation, risk |
| Industrial | 6 | Manufacturing, processing, large storage, high upkeep |

Ownership is explicit: personal, organization-owned, or leased. Seizure by
police or capture in war moves ownership through a recorded transaction.
Valuation = purchase cost adjusted by district and upgrades, used for sale,
loan collateral and war spoils.

## 9. Cities, districts and the city map

**5 fictional cities, 52 districts** (10–11 per city). No real places.

| City | Character | Special traits |
| --- | --- | --- |
| Vesper Bay | Port city, smuggling and docks | Port, customs, trade routes |
| Caldera Flats | Industrial, unions, manufacturing | Factories, rail, heavy police patrols |
| Saint Armand | Old-money, finance and politics | Banks, courts, high-value targets |
| Kestrel Heights | Nightlife, media, entertainment | Clubs, casinos, celebrity targets |
| Ironhaven | Rust-belt, gangs, low property values | Cheap warehouses, high street crime |

Each district has: id, city, name, type (docks, downtown, industrial, suburb,
old town, financial, nightlife, residential, campus, airport, parklands,
undercity), population, wealth, crime rate, opportunity, base influence,
security level, police precinct, owner organization (or none), control %,
output (cash per day and influence per day), district bonuses to businesses
and properties, adjacency list (which districts it borders), and an interactive
map polygon.

**Map play (mouse only):**
- The City Map shows districts as selectable regions colored by owner and
  control intensity, with icons for police level, unrest and active battles.
- Click a district → District screen: stats, owners, control breakdown,
  businesses, assets, active operations, history.
- Actions: **Invest** (money → influence), **Build influence** (reputation and
  presence → control), **Contest** (attack a rival's control in a district),
  **Defend** (assign crew, spend cash and equipment), **Ally** (support an
  owner in exchange for terms), **Negotiate** (demands or offers with a rival or
  AI org), **Tax** (collect from controlled districts with an unrest cost).
- Control ranges 0–100. An organization with more control than all others
  combined and at least 50 controls the district: it gets output, can tax, can
  set a district policy and can build there at a discount.
- Districts change hands through influence, war outcomes, politics and events,
  never by a single hidden roll.

## 10. Organizations

- Create with custom name, emblem (layered shapes/monogram, not uploaded
  images in v1), color from a fixed palette, tag.
- **Hierarchy:** configurable ranks. Templates come with 10 ranks; the leader
  can rename, reorder and edit permissions of ranks below Leader. The Leader
  rank is fixed. Permissions include: invite, kick, treasury withdraw, spend
  limits, manage assets, start war, diplomacy, edit announcements, manage
  roster, recruitment settings.
- **Roster:** members with rank, joined date, contribution, last seen, status.
- **Treasury:** org bank account with a ledger, deposit and withdraw
  permissions, spend limits per rank.
- **Shared assets:** businesses, properties, vehicles and influence owned by
  the org. Members can be assigned to manage them.
- **Upgrades:** HQ (org seat city), vault (treasury cap), training room (crew
  bonus), legal team (police defense), PR (reputation), intelligence desk
  (scout accuracy), each with tiers and upkeep.
- **Announcements** and **private org chat**.
- **Diplomacy:** relations with other orgs and AI orgs: neutral, friendly,
  allied, rival, at war; treaties and ceasefires; trade agreements.
- **Succession:** designated successor; on leader absence beyond a configurable
  period or on retirement, leadership passes to the successor or an election
  among officers. A leaving leader without successor triggers an officer vote.
- Recruitment settings: open, approval, invite only; minimum rank; application
  message.

## 11. Crew

A crew is a player's personal team of NPC specialists (distinct from an
organization's members) used for group crime roles and warfare assignments.
Crew members have a role, skill level, wage, loyalty and status (idle, on
operation, injured, arrested, gone). Hire via Recruitment (rank, connections,
reputation, and district talent set the pool). Training and gear improve them.
They are an asset with cost and risk, not disposable tokens.

## 12. Warfare

Wars are planned operations, not automatic dice.

1. **Declare** — casus belli required (rivalry, district contest, broken
   treaty, contract). Declaring costs respect and money and may upset allies.
2. **Plan** — pick a target (district, business, property, convoy, HQ), an
   objective (capture, raid, sabotage, assassinate leader, blockade), a date
   window in ticks, forces (crew, members, equipment, vehicles), and a budget.
3. **Assign** — assign members and crew to roles: assault, support, defense,
   logistics, intelligence. Each role has requirements; screens show total
   attack and defense values and estimated success range.
4. **Resolve** — at the tick, the battle resolves deterministically from
   assigned forces, modifiers, district defense, intelligence and seeded RNG.
   Both sides get a battle report.
5. **Consequences** — losses (injuries, arrests, destroyed equipment), gains
   (control, assets, spoils), heat, reputation, and a change in the district.
6. **End** — victory condition per war (control % threshold, capital capture,
   asset value destroyed, or leader capture). Ends by victory, treaty or
   ceasefire.

Treaties: non-aggression, alliance (mutual defense), trade (fee discount),
district partition. Ceasefire: ends an active war after a delay both sides
accept; a broken ceasefire has a reputation penalty. Betrayal is allowed and
recorded. AI organizations use the same war system with real state.

## 13. Economy (summary)

See [ECONOMY_DESIGN.md](ECONOMY_DESIGN.md). Wallet, bank, deposits and
withdrawals, transfers, org treasury, taxes, fees, loans, debt, interest,
investments, and a double-entry ledger. Player marketplace with fixed-price
listings, bids, timed auctions and direct trades. Vehicles are strategic
assets: 44 types (motorcycles, cars, vans, trucks, armored, luxury, boats,
aircraft), with stats (speed, cargo, armor, stealth, crew capacity, upkeep),
roles in operations and war, garage storage, condition, and registration risk.

## 14. Politics

An alternative path to power.

- Each city has a mayor, a city council (5 seats), a police chief (appointed
  by the mayor) and an attorney general. Elections every 8 weeks of world time
  (4-week term + 4-week campaign).
- **Influence** is the political currency, earned from district control,
  business reputation, donations, media, favours and events.
- **Elections:** run for council or mayor. Campaign spending, endorsements,
  policy promises, and leverage (blackmail from intelligence, campaign
  donations from businesses). Every candidate's support is visible; results are
  deterministic from support plus a seeded event swing.
- **Policies:** mayor and council pass policies: police funding (more
  investigations, safer districts), business tax, contraband tolerance (less
  smuggling heat), zoning (business/property bonuses), curfew, anti-racketeering
  (stronger cases), port autonomy (trade). Policies have real effects on every
  player and AI organization in that city.
- **Favours:** gained by doing work for politicians or officials; spent to
  pause an investigation, get a permit, leak a case, change a vote, or warn of
  a raid. Favours have a shelf life and can be exposed.
- **Corruption risk:** high office and many favours raise the chance of an
  investigation. Politics is a real alternative to war: you can protect a
  district with a friendly mayor or hurt a rival with a police funding policy.

## 15. Police

- **Wanted level** 0–5 for each character per city. It rises with evidence
  from crimes and falls slowly with time, safehouses, bribes and lawyers.
- **Evidence** is tracked per case: each crime creates or adds to a case with
  evidence points. Police work the case up over ticks: investigation progress,
  then a warrant, then an arrest attempt, then trial if arrested.
- **Surveillance** (from Intelligence crimes, high heat or a policy) raises
  arrest risk and may reveal assets. Counter-surveillance skills reduce it.
- **Arrest risk** is shown as a range on relevant screens. On arrest: jail for
  a number of ticks, asset seizure of a portion, case reset; crew members who
  were involved may be arrested too. Jail can be shortened with a lawyer, a
  favour, a bribe or an escape operation.
- **Seizure and recovery:** seized assets go to a city auction after a delay.
  The player can recover them by buying them back, winning an appeal (lawyer +
  favour + low evidence), or stealing them back with an operation.
- **AI organizations and players** are treated under the same rules. Police is
  simulated non-player machinery, not an organization the player can join.

## 16. Social

Global chat (per world, public), local chat (city/district channel), private
messages, org chat, friends (requests, list, online status), blocks, reports
to host, public profiles, alliances and rivalries including formal
declarations. All over P2P. Messages are size-capped and rate-limited. Chat is
stored in a bounded local history and in the world log only if the host
chooses to persist it (default: not persisted beyond the world's recent log).

## 17. World simulation and AI organizations

AI organizations are real actors with state: name, leader, cities, money in
the ledger, businesses, properties, crew, districts, relations, goals,
personality (aggressive, cautious, greedy, political) and memory of recent
actions. They pursue goals through the same rules as players: buy, build,
contest, negotiate, bribe, run crimes (abstracted), declare war, run for
office, make peace. They respond to the player's actions: a district contested
by the player gets defended; a war declaration triggers allies; a police
funding policy makes smuggling riskier.

World events: **120 events** (city scandals, raids, strikes, hurricanes,
market shocks, gang truces, election surprises, port closures, informant
confessions, festivals). Each event has trigger conditions, weight, cooldown,
scope (world/city/district/org/character), choices or automatic effects, and
lasting modifiers. Events are driven by world state, not pure chance.

Deterministic: the simulation is a pure function of state, tick and content
(see ARCHITECTURE). Saving and replaying gives the same history.

## 18. Content targets

| Content | Target | Phase 6 check |
| --- | --- | --- |
| Cities | 5 | count test |
| Districts | 50+ (planned 52) | count test |
| Crime operations | 100+ (planned 110) | count test, 10 categories |
| Business types | 30+ (planned 32) | count test, 8 industries |
| Property types | 50+ (planned 54) | count test, 9 classes |
| Equipment items | 100+ (planned 110) | count test |
| Vehicles | 40+ (planned 44) | count test |
| Skills | 20+ (planned 24) | count test |
| Criminal ranks | 11 | fixed |
| Org ranks | 10+ per template | count test |
| Achievements | 50+ (planned 56) | count test |
| World events | 100+ (planned 120) | count test |
| AI organizations | 8 pre-built templates + generated | count test |
| Industries | 8 | count test |
| Progression paths | Crime, business, property, politics, war, organization, market | design review |

Every item must be reachable through the engine and referenced by a test.
Counters on any screen come from the loaded content and real state.

## 19. Screen map (42 screens)

The brief names 39 screens and states 42. Three screens were added to close
real gaps in the brief's own feature list: **Character Creation** (new game
flow), **Player Profile** (social "profiles" feature), and **Trade** (direct
player-to-player trades, listed separately from marketplace and auctions).
If Teck prefers other screens for the last three, only the checklist and
routes change.

| # | Screen | Nav group | Purpose |
| --- | --- | --- | --- |
| 1 | Dashboard | Home | Overview, active ops, alerts, quick actions |
| 2 | Character Creation | Onboarding | Background, 9 attributes, first look, name, world pick |
| 3 | Profile | My Empire | Own character sheet, record, titles, portrait |
| 4 | Inventory | My Empire | Equipment, items, intel, discoveries, use/equip/transfer |
| 5 | Skills | My Empire | 4 trees, point spend, respec info |
| 6 | Criminal Career | My Empire | Rank, permissions, XP, next rank requirements, bonus |
| 7 | Crime Catalogue | Crimes | Filterable catalogue, requirements, success preview |
| 8 | Crime Details | Crimes | Full operation brief, commit, crew assembly |
| 9 | Active Ops | Crimes | Running operations, timers, cancel, results |
| 10 | Businesses | Businesses | Owned and available businesses, staff, upgrades, sell |
| 11 | Properties | Businesses | Owned and available properties, upgrades, valuation |
| 12 | City Map | Territory | Interactive 5-city district map with control overlay |
| 13 | District | Territory | District detail and influence/contest/ally actions |
| 14 | Territory | Territory | All holdings, output summary, control overview |
| 15 | Organization | Crew | Org overview, treasury, upgrades, announcements, settings |
| 16 | Roster | Crew | Members, ranks, contribution, invites |
| 17 | Member | Crew | Single member detail and management actions |
| 18 | Recruitment | Crew | Crew hiring pool, candidates, training, dismiss |
| 19 | Warfare | Wars | Active wars, declarations, war score, history |
| 20 | Battle Planning | Wars | Plan and assign a battle, preview odds, commit |
| 21 | Reports | Wars | Battle reports, operation reports, event digests |
| 22 | Diplomacy | Wars | Relations, treaties, ceasefires, alliances, rivals |
| 23 | Marketplace | Marketplace | Listings, search, filters, buy, sell, your listings |
| 24 | Auction | Marketplace | Live timed auctions, bid, watch, history |
| 25 | Trade | Marketplace | Direct trade offers with another player or org |
| 26 | Banking | Economy | Wallet, bank, loans, interest, transfers, treasury |
| 27 | Financial History | Economy | Ledger, filters, income/expense breakdown, audit |
| 28 | Garage | My Empire | Vehicles, condition, registration, assign to roles |
| 29 | Politics | Power | City offices, elections, policies, favours, influence |
| 30 | Police | Power | Wanted levels, cases, evidence, arrests, seizures |
| 31 | World Events | World | Active and past world events and effects |
| 32 | Leaderboards | World | Rankings across categories, season standings |
| 33 | Achievements | My Empire | Progress, rewards, locked/unlocked |
| 34 | Notifications | Home | All alerts, filters, read state |
| 35 | Friends | Social | Friends list, requests, online state, block list |
| 36 | Messages | Social | Private message threads |
| 37 | Global Chat | Social | World, city and org chat channels |
| 38 | Settings | More | Audio, display, accessibility, data, network, backup |
| 39 | Multiplayer Browser | More | Friends/LAN/Public world lists, join, invite |
| 40 | World Creation | More | Create Solo, Friends or Public world, rules, password |
| 41 | World Administration | More | Host tools: players, bans, pause, save, snapshot, restore, logs |
| 42 | Player Profile | Social | Another player's public profile, record, org, actions |

Navigation: top nav (Home, My Empire, Crimes, Businesses, Territory, Crew,
Wars, Marketplace, More) leads to groups; each group opens a sub-navigation
with its screens. Every screen is reachable in at most two clicks.

## 20. Audio and motion

- Audio: low ambient city bed, restrained UI clicks and confirm tones,
  optional music track. Separate sliders for master, music, effects, ambience;
  mute; off by default on first launch until the player opts in.
- Motion: 120–200 ms ease-out transitions for panels, numbers counting up in
  reports, map highlight pulses. Respect reduced motion. No animation on large
  lists while scrolling. No canvas particle effects.

## 21. Onboarding

First launch → choose Solo or browse worlds → Character Creation (name,
background which sets starting attribute bias, 3 attribute points to place) →
short contextual hints on the Dashboard pointing at Crime Catalogue, first
business and the City Map. Hints are dismissible and never block play.

## 22. Win state and seasons

There is no single "game over". Goals a player can pursue: reach Don, control
a majority of a city's districts, lead the top organization, win the mayor's
office, complete the achievement collection. Seasons (8 weeks) freeze a
scoreboard with titles and cosmetic badges; world state continues.

## 23. Open design questions for Teck

1. Business count: 12 (systems summary) or 32 (content target)? Default: 32.
2. The three added screens (Character Creation, Player Profile, Trade) — keep
   or replace?
3. Are AI organizations present in Public Community worlds by default, or
   optional per world? Default: optional, on for Solo and Friends.
4. Season length: 8 weeks default. Confirm.
5. Jail: real-time ticks (default, up to 24 h world time) or shortened only by
   lawyer/favour. Confirm the maximum.
