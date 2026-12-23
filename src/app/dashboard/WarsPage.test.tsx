import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";

import * as ipc from "../../lib/ipc";
import type { DashboardView, DemandTributeResult, OfferTruceResult, PressRivalResult } from "../../lib/ipc";
import { WarsPage } from "./WarsPage";
import { dashboardView, readyState } from "./testFixtures";

vi.mock("../../lib/ipc", () => ({
  dashboard: vi.fn(),
  pressRival: vi.fn(),
  declareWar: vi.fn(),
  offerTruce: vi.fn(),
  demandTribute: vi.fn(),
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

  it("shows war state, both last raids, next action and the readable war record", async () => {
    const base = dashboardView();
    const withWar: DashboardView = dashboardView({
      territory: {
        ...base.territory,
        rivals: base.territory.rivals.map((rival) =>
          rival.id === "ai-org-1"
            ? {
                ...rival,
                atWar: true,
                warState: "war",
                warStateLabel: "At war",
                canDeclareWar: false,
                declareWarBlockReason: "You are already at war with Vesper Dockers.",
                canOfferTruce: true,
                offerTruceBlockReason: null,
                lastRaidOutcome: "raided",
                lastRaidOutcomeLabel: "Raided your district",
                lastRaidDistrictName: "Lantern Quarter",
                lastRaidTimeLabel: "Day 3, 08:00",
                lastRaidReason: "Vesper Dockers raided Lantern Quarter. Attack 61 vs Defence 44.",
                lastAttackOutcome: "softened",
                lastAttackOutcomeLabel: "Softened",
                lastAttackDistrictName: "Harbor Row",
                lastAttackTimeLabel: "Day 3, 09:00",
                lastAttackReason: "Your crew softened Harbor Row. Attack 52 vs Defence 61.",
                lastAttackCostDisplay: "$2,500.00",
                incomePenaltyLabel: "Income down 10% · 2d",
                nextAction: "At war: attack Harbor Row from District detail or offer a truce.",
              }
            : rival,
        ),
        warLog: [
          {
            rivalId: "ai-org-1",
            rivalName: "Vesper Dockers",
            districtId: "harbor_row",
            districtName: "Harbor Row",
            atTick: 30_000_000,
            timeLabel: "Day 3, 09:00",
            attacker: "player",
            attackerLabel: "Your crew",
            kind: "attack",
            kindLabel: "Attack",
            outcome: "softened",
            outcomeLabel: "Softened",
            attackScore: 52,
            defenseScore: 61,
            costCents: 250_000,
            costDisplay: "$2,500.00",
            reason: "Your crew softened Harbor Row. Attack 52 vs Defence 61.",
          },
          {
            rivalId: "ai-org-1",
            rivalName: "Vesper Dockers",
            districtId: "lantern_quarter",
            districtName: "Lantern Quarter",
            atTick: 29_990_000,
            timeLabel: "Day 3, 08:00",
            attacker: "rival",
            attackerLabel: "Vesper Dockers",
            kind: "counter_raid",
            kindLabel: "Counter-raid",
            outcome: "raided",
            outcomeLabel: "Raided",
            attackScore: 61,
            defenseScore: 44,
            costCents: 0,
            costDisplay: "No cash paid",
            reason: "Vesper Dockers raided Lantern Quarter. Attack 61 vs Defence 44.",
          },
        ],
      },
    });
    mocked.dashboard.mockResolvedValue(readyState({ territory: withWar.territory }));
    renderPage();

    const panel = await screen.findByRole("region", { name: "Rivals" });
    const dockers = within(panel).getByRole("listitem", { name: "Rival: Vesper Dockers" });
    expect(within(dockers).getByText("At war")).toBeInTheDocument();
    expect(within(dockers).getByText(/Their last raid: Raided your district · Lantern Quarter · Day 3, 08:00/)).toBeInTheDocument();
    expect(within(dockers).getByText(/Your last attack: Softened · Harbor Row · Day 3, 09:00 · \$2,500\.00/)).toBeInTheDocument();
    expect(within(dockers).getByText("Income down 10% · 2d")).toBeInTheDocument();
    expect(within(dockers).getByText(/Next: At war: attack Harbor Row/)).toBeInTheDocument();
    expect(within(dockers).getByRole("button", { name: "Declare war" })).toBeDisabled();
    expect(within(dockers).getByText("You are already at war with Vesper Dockers.")).toBeInTheDocument();
    expect(within(dockers).getByRole("button", { name: "Offer truce" })).toBeEnabled();

    const record = screen.getByRole("region", { name: "War record" });
    const entries = within(record).getAllByRole("listitem");
    expect(entries).toHaveLength(2);
    expect(within(entries[0]!).getByText(/Attack · Harbor Row/)).toBeInTheDocument();
    expect(within(entries[0]!).getAllByText(/Attack 52 vs Defence 61/).length).toBeGreaterThan(0);
    expect(within(entries[0]!).getByText("$2,500.00")).toBeInTheDocument();
    expect(within(entries[1]!).getByText(/Counter-raid · Lantern Quarter/)).toBeInTheDocument();
    expect(within(entries[1]!).getByText(/Vesper Dockers raided Lantern Quarter/)).toBeInTheDocument();
  });

  it("declares war behind a confirm and reports the engine result", async () => {
    const base = dashboardView();
    const atWar = dashboardView({
      territory: {
        ...base.territory,
        rivals: base.territory.rivals.map((rival) =>
          rival.id === "ai-org-1"
            ? {
                ...rival,
                atWar: true,
                warState: "war",
                warStateLabel: "At war",
                canDeclareWar: false,
                declareWarBlockReason: "You are already at war with Vesper Dockers.",
                nextAction: "At war: attack Harbor Row from District detail.",
              }
            : rival,
        ),
      },
    });
    mocked.dashboard.mockResolvedValue(readyState());
    mocked.declareWar.mockResolvedValue({
      notice: {
        action: "declare_war",
        rivalId: "ai-org-1",
        rivalName: "Vesper Dockers",
        title: "War declared",
        message: "You declared war on Vesper Dockers. $5,000.00 paid. Attacks on its districts are now unlocked.",
        costCents: 500_000,
        costDisplay: "$5,000.00",
        stateHash: "w".repeat(64),
      },
      dashboard: atWar,
    });
    renderPage();

    const panel = await screen.findByRole("region", { name: "Rivals" });
    const dockers = within(panel).getByRole("listitem", { name: "Rival: Vesper Dockers" });
    fireEvent.click(within(dockers).getByRole("button", { name: "Declare war" }));
    const dialog = screen.getByRole("dialog", { name: "Confirm declaring war" });
    expect(within(dialog).getByRole("heading", { name: "Declare war on Vesper Dockers?" })).toBeInTheDocument();
    expect(within(dialog).getByText(/Pay \$5,000\.00 from your wallet through the ledger/)).toBeInTheDocument();
    expect(within(dialog).getByText(/becomes hostile and may counter-raid/)).toBeInTheDocument();
    expect(within(dialog).getByText(/Attacks on this rival's districts unlock from District detail for \$2,500\.00 each/)).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: "Declare war · $5,000.00" }));

    await waitFor(() => {
      expect(mocked.declareWar).toHaveBeenCalledWith({ rivalId: "ai-org-1" });
    });
    const result = await screen.findByRole("dialog", { name: "War result" });
    expect(within(result).getByRole("heading", { name: "War declared" })).toBeInTheDocument();
    expect(within(result).getByText(/You declared war on Vesper Dockers\. \$5,000\.00 paid/)).toBeInTheDocument();
    fireEvent.click(within(result).getByRole("button", { name: "Close" }));
    expect(within(within(panel).getByRole("listitem", { name: "Rival: Vesper Dockers" })).getByText("At war")).toBeInTheDocument();
  });

  it("offers a truce and shows a clear refusal with the cooldown", async () => {
    const base = dashboardView();
    const hostile = dashboardView({
      territory: {
        ...base.territory,
        rivals: base.territory.rivals.map((rival) =>
          rival.id === "ai-org-2"
            ? {
                ...rival,
                atWar: true,
                warState: "war",
                warStateLabel: "At war",
                stance: "hostile",
                stanceLabel: "Hostile",
                canDeclareWar: false,
                declareWarBlockReason: "You are already at war with Crimson Court.",
                canOfferTruce: true,
                offerTruceBlockReason: null,
              }
            : rival,
        ),
      },
    });
    const refused: OfferTruceResult = {
      notice: {
        action: "truce",
        rivalId: "ai-org-2",
        rivalName: "Crimson Court",
        accepted: false,
        title: "Truce Refused",
        message: "Crimson Court refused your truce. No gift was paid. You may offer again after 10 days.",
        reason: "Crimson Court is aggressive and stronger than your crew; it sees no reason to pause.",
        giftCents: 300_000,
        giftDisplay: "$3,000.00",
        truceDaysLeft: 0,
        truceUntilTick: null,
        cooldownDaysLeft: 10,
        stateHash: "t".repeat(64),
      },
      dashboard: hostile,
    };
    mocked.dashboard.mockResolvedValue(readyState({ territory: hostile.territory }));
    mocked.offerTruce.mockResolvedValue(refused);
    renderPage();

    const panel = await screen.findByRole("region", { name: "Rivals" });
    const crimson = within(panel).getByRole("listitem", { name: "Rival: Crimson Court" });
    fireEvent.click(within(crimson).getByRole("button", { name: "Offer truce" }));
    const dialog = screen.getByRole("dialog", { name: "Confirm truce offer" });
    expect(within(dialog).getByRole("heading", { name: "Offer a truce to Crimson Court?" })).toBeInTheDocument();
    expect(within(dialog).getByText(/Offer a gift of \$3,000\.00\. It is paid only if Crimson Court accepts/)).toBeInTheDocument();
    expect(within(dialog).getByText(/raids and attacks stop for 15 days/)).toBeInTheDocument();
    expect(within(dialog).getByText(/10-day cooldown/)).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: "Offer truce · $3,000.00" }));
    await waitFor(() => {
      expect(mocked.offerTruce).toHaveBeenCalledWith({ rivalId: "ai-org-2" });
    });
    const result = await screen.findByRole("dialog", { name: "War result" });
    expect(within(result).getByRole("heading", { name: "Truce Refused" })).toBeInTheDocument();
    expect(within(result).getByText(/No gift was paid\. You may offer again after 10 days/)).toBeInTheDocument();
  });

  it("demands tribute and shows the refusal reason when the rival will not pay", async () => {
    mocked.dashboard.mockResolvedValue(readyState());
    const refused: DemandTributeResult = {
      notice: {
        action: "tribute",
        rivalId: "ai-org-2",
        rivalName: "Crimson Court",
        accepted: false,
        title: "Tribute Refused",
        message: "Crimson Court refused your $2,500.00 demand. No cash moved. You may demand again after 7 days.",
        reason: "Crimson Court refuses a weaker demand from a crew it does not fear.",
        amountCents: 250_000,
        amountDisplay: "$2,500.00",
        cooldownDaysLeft: 7,
        stateHash: "u".repeat(64),
      },
      dashboard: dashboardView(),
    };
    mocked.demandTribute.mockResolvedValue(refused);
    renderPage();

    const panel = await screen.findByRole("region", { name: "Rivals" });
    const crimson = within(panel).getByRole("listitem", { name: "Rival: Crimson Court" });
    fireEvent.click(within(crimson).getByRole("button", { name: "Demand tribute" }));
    const dialog = screen.getByRole("dialog", { name: "Confirm tribute demand" });
    expect(within(dialog).getByText(/Demand \$2,500\.00 from Crimson Court's cash pool/)).toBeInTheDocument();
    expect(within(dialog).getByText(/A rival that cannot pay always refuses/)).toBeInTheDocument();
    expect(within(dialog).getByText(/7-day cooldown/)).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: "Demand $2,500.00" }));
    await waitFor(() => {
      expect(mocked.demandTribute).toHaveBeenCalledWith({ rivalId: "ai-org-2" });
    });
    const result = await screen.findByRole("dialog", { name: "War result" });
    expect(within(result).getByRole("heading", { name: "Tribute Refused" })).toBeInTheDocument();
    expect(within(result).getByText(/No cash moved\. You may demand again after 7 days/)).toBeInTheDocument();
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
