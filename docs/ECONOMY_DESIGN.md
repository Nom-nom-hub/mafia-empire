# Economy Design

Status: Stage 1 baseline. All money values in this document are design
intentions. Tuning happens in Phase 6 with simulation reports.

## 1. Rules of the economy

1. **Integer cents.** Every amount is an `i64` in cents (`$1.00 = 100`). No
   floating point. Percentages are basis points (1% = 100 bps) applied with
   integer math and documented rounding.
2. **Double-entry ledger.** Every money movement is a transaction with two or
   more postings, debits equal credits. Balances are caches; the ledger is the
   truth and can rebuild any balance.
3. **No hidden money.** Nothing creates or destroys cash outside a named
   faucet or sink account. A conservation check runs in tests and on every
   snapshot.
4. **No negative balances** except an explicit loan principal and its interest
   account. A transaction that would make a wallet, bank, or treasury negative
   without an allowed credit line is rejected before posting.
5. **Every fee, tax and price has an owner.** Fees and taxes go to a named
   account (city treasury, bank reserve, escrow, sink), never into a void.

## 2. Accounts (chart of accounts)

| Account type | Examples | Normal balance |
| --- | --- | --- |
| Player wallet | `player:<id>:wallet` | debit |
| Player bank | `player:<id>:bank` | debit |
| Organization treasury | `org:<id>:treasury` | debit |
| Escrow | `escrow:market:<listing_id>`, `escrow:auction:<id>`, `escrow:trade:<id>`, `escrow:war:<id>` | debit |
| Entity / system | `entity:<org_or_business_id>:operating`, `npc_org:<id>:wallet` | debit |
| Bank reserve | `bank:reserve` | credit |
| City treasury | `city:<id>:treasury` | credit |
| Loan principal | `player:<id>:loan_principal` | credit |
| Loan interest | `player:<id>:loan_interest` | credit |
| Sinks | `sink:tax`, `sink:fee`, `sink:upkeep`, `sink:wages`, `sink:bribe`, `sink:destruction`, `sink:interest` | credit |
| Sources | `source:mint` (only for initial grants), `source:reward` | credit |

A player's **net worth** = wallet + bank − loan principal − loan interest +
asset valuation (businesses, properties, vehicles at valuation) + share of org
treasury (if member). Net worth never includes expected or uncollected income.

## 3. Faucets (money enters the game)

| Faucet | Who | Cap or control |
| --- | --- | --- |
| Starting cash | New character | Fixed by background; one time per character |
| Crime rewards | Crime operations | Per-operation range; limited by energy, cooldown, risk of loss and arrest |
| Business revenue | Owned businesses | Comes from the business's customer revenue account; capped by capacity, staff and district demand; requires upkeep and wages |
| Property income | Commercial, nightclubs | Same as business: capacity and demand capped |
| District output | Controlled districts | Daily amount set by district stats and control; reduced by unrest, security and war |
| Market and auction sales | Player to player | Transfers between players; house fee goes to a sink. No new money |
| Contracts and events | Occasional | Bounded, content-defined, with cooldown |
| Loans | Bank | Creates principal as a liability; interest is a sink. Not a faucet in net worth |

Player-to-player trades do not create money. The economy's total money grows
only through faucets and shrinks through sinks.

## 4. Sinks (money leaves the game)

| Sink | Trigger | Size (design band) |
| --- | --- | --- |
| Business purchase | Buy a business | 100% of price (to the seller or to the market) |
| Upkeep and wages | Every income interval | 25–55% of gross revenue depending on type and staffing |
| Property upkeep | Every day of world time | 2–8% of purchase value per week |
| Energy refill or skip | Optional convenience | Small; never required to play |
| Crime costs | Gear, bribes, crew fees, vehicles | Per operation |
| Heat and police | Bribes, lawyers, fines, seized assets | Scales with wanted level and evidence |
| Market fee | Each sale | 5% of sale price |
| Auction fee | Each completed auction | 5% of final price, paid by seller |
| Transfer tax | Player-to-player cash transfers above a small free amount | 2% above threshold |
| Loan interest | Per day of world time on outstanding principal | 1.5% per day (design band), simple interest |
| War costs | Forces, equipment losses, war chest | Player-set budget, lost on destruction |
| Political costs | Campaign spending, donations, favours | Per action |
| Org creation and upgrades | One-time plus upkeep | Content-defined |
| Jail and release | Bail, lawyer | Scales with sentence |

Sinks must exceed faucets for a mature economy. The Phase 6 economy report
simulates 60 world days with 8 AI organizations and checks the money supply
curve.

## 5. Wallets, banks, loans, transfers, treasury

- **Wallet:** cash on hand. No interest. Cap per rank (limits loss on arrest,
  robbery events and seizure). Cash is what crime pays into.
- **Bank:** safe from arrest and most seizures. Deposits and withdrawals are
  instant and recorded. Withdrawal limits per tick at low ranks (anti-laundering).
  Interest on deposits is 0% by default (keeps loans the only interest sink).
- **Loans:** amount limited by rank, net worth and bank relationship; term
  fixed; simple daily interest; missed payments add a late fee and lower the
  credit limit; default freezes new loans and lets the bank seize collateral
  (a property or business named at loan time).
- **Transfers:** player to player or player to org treasury. Immediate in the
  same world; protected by amount limits, tax above threshold, and confirmation.
  A player cannot send money to themselves through an org to dodge tax (the
  ledger records the accounts and tests check for loops).
- **Org treasury:** fed by member contributions, business income assigned to
  the org and war spoils. Withdrawals obey rank spend limits. Every org
  withdrawal shows in the member's personal ledger and the org ledger.
- **War chest:** locked escrow for a declared war; unspent funds return on
  peace.

## 6. Prices and the player market

- **NPC baseline prices** are content-defined per item, vehicle and property
  and act as a ceiling/floor reference. They drift with world events and city
  supply/demand by a small bounded amount.
- **Marketplace (fixed price):** seller posts an item, vehicle or property with
  a price, duration and optional minimum reputation for buyers. Item goes into
  escrow until sold or expired. Buyers can make an offer (seller accepts or
  declines). 5% fee on sale.
- **Auctions (timed):** start price, reserve price, minimum increment, end
  tick. Bids are posted to escrow (the bid amount is held while leading) and
  returned instantly when outbid. Anti-sniping: a bid in the last 2 ticks
  extends the end by 2 ticks, up to 5 times. At the end: highest bid wins or
  the auction passes. Reserve not met → no sale. Seller pays the fee.
- **Direct trades:** two parties add items, vehicles and cash to a trade;
  both sign the final trade intent; the host applies both sides atomically or
  neither. Reputation and history visible.
- **Seller reputation:** per-world score from completed sales, disputes,
  cancellations and host rulings. Shown on every listing.
- **Dupe protection:** item and vehicle ownership is one row per unique
  instance with an owner reference and a version; escrow removes it from the
  owner's usable inventory; one listing per instance; all trades in one
  transaction. No "trade while listed" is possible.

## 7. Asset valuation

| Asset | Valuation |
| --- | --- |
| Business | Purchase price + 60% of upgrade cost, scaled by district modifier and last 7 days of revenue (bounded 0.5× to 1.5×) |
| Property | Purchase price + 70% of upgrade cost, scaled by district modifier |
| Vehicle | Purchase price × condition (0–100%) × market drift |
| Item | Last accepted market price or NPC baseline, whichever is lower |

Valuation is used for net worth, loan collateral, seizure value and war spoils.
It is deterministic and recomputed at tick boundaries.

## 8. Taxes and fees

| Tax / fee | Collected by | Rate |
| --- | --- | --- |
| Market sale fee | City treasury (50%) and sink (50%) | 5% |
| Auction fee | City treasury | 5% |
| Transfer tax | Sink | 2% on amounts above $10,000 |
| Business tax | City treasury, set by city policy | 5–15% of business profit |
| District tax (player-controlled district) | Controlling org | 0–10% of business revenue in that district; raises unrest |
| Bank loan interest | Sink | 1.5% per day simple, content-tuned |
| War reparation | Winner's treasury | Content or treaty defined |

City policy can change business tax and police funding. Every tax posting is
visible in the Financial History screen with the policy that caused it.

## 9. Ledger invariants (tested)

1. For every transaction: sum of debits = sum of credits.
2. For every account: balance = sum(postings) computed from the ledger, equal
   to the cached balance after every commit.
3. Global conservation: sum of all account balances = 0.
4. No balance below the allowed credit line (only loan accounts may be
   negative; wallets, banks, treasuries and escrow never go negative).
5. Escrow totals equal the sum of active listing, bid, trade and war escrow.
6. Replaying the ledger from the genesis snapshot reproduces all balances.
7. A rejected command posts nothing.

## 10. Ledger schema (summary)

`ledger_transactions(id, world_id, tick, created_utc_ms, kind, actor_id,
ref_type, ref_id, idempotency_key, memo)` and `ledger_entries(tx_id, account,
direction, amount_cents)` with `account` indexed. Every table that holds money
(wallet, bank, treasury, loan) carries a `balance_version` updated in the same
transaction as the postings.

## 11. Currency and the progression currency

- **Cash ($)** is the only money.
- **Influence** is a non-cash political resource, earned by actions, not bought
  with real money.
- **Respect** is a social score, not spendable.
- **Progression currency (tokens):** a premium-free currency earned only by
  playing (achievements, seasons, milestones). Spent on cosmetic titles,
  portraits, emblems and convenience items that do not affect power. No
  purchase with real money, no external payment, ever.

## 12. Anti-abuse controls

- Per-tick transaction rate limit per player; per-tick listing limit.
- Price sanity bounds: a listing more than 5× the NPC baseline is flagged in
  the UI (allowed, but shown as "above market").
- Self-trade detection: same owner or same org on both sides of a trade is
  rejected as a non-transfer.
- New-player trade limits: low ranks cannot trade high-value assets until a
  rank threshold (reduces mule accounts).
- Host sees all ledger transactions in World Administration; a host can freeze
  a suspicious transaction pending review, and the log records the freeze.
