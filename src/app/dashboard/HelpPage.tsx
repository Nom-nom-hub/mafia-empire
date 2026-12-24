import { ArrowLeft, CircleHelp, Clock, MousePointer2, RefreshCw, Save, Swords, Target } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Navigate, useNavigate } from "react-router-dom";

import { dashboard, type DashboardView } from "../../lib/ipc";
import { DashboardTopNav } from "./DashboardTopNav";
import { ResourceStrip } from "./ResourceStrip";

type Phase = "loading" | "ready" | "error";

const CONTROLS: { icon: typeof MousePointer2; title: string; lines: string[] }[] = [
  {
    icon: MousePointer2,
    title: "Mouse and top navigation",
    lines: [
      "Use the top navigation to open Home, Properties, Crimes, Businesses, Territory, Crew, Wars and Police.",
      "Use More for Campaign Tracks, Events, Help & Controls and System.",
      "Click cards, rows and buttons to open a detail or start an action. Confirmation dialogs show the cost before money moves.",
    ],
  },
  {
    icon: Clock,
    title: "Time and the world clock",
    lines: [
      "The world runs on the real clock, one tick every 60 seconds. A day ends at 00:00 UTC.",
      "The dashboard refreshes every 5 seconds. Offline catch-up advances missed ticks, capped at 8 hours.",
      "Income, wages, rival claims, police checks and campaign milestones resolve at day boundaries.",
    ],
  },
  {
    icon: Save,
    title: "Saves and backups",
    lines: [
      "The game saves automatically in a local SQLite database after every action and tick. There is no separate save button.",
      "On Windows, saves live in %APPDATA%\\com.mafiaempire.desktop\\worlds\\solo.db and backups in %APPDATA%\\com.mafiaempire.desktop\\backups\\solo\\.",
      "System shows the headless proof database (worlds\\proof.db), its save format and its integrity check. The proof database is separate from the live save. If the main save is damaged, the newest good backup loads automatically.",
    ],
  },
  {
    icon: Target,
    title: "Campaign and milestones",
    lines: [
      "Hold 70.0% of city control for 10 days to earn Boss of the City. Play continues, rivals come back for their districts and a federal task force opens.",
      "The City Sovereign stretch goal is 90.0% for 20 days. Campaign Tracks lists all ten ordered milestones and their rewards.",
      "Milestone rewards pay automatically once per run. A loss ends the run with a score, rank and legacy record.",
    ],
  },
  {
    icon: Swords,
    title: "Crew, wars and police",
    lines: [
      "Recruit Member opens the Crew screen. Hire helpers with a hire fee, assign them to jobs, train skills and pay daily wages.",
      "Declare war on a rival from Wars or a district detail, then attack districts and offer peace or demand tribute when the rules allow.",
      "Crimes and wars raise heat. Heat opens investigations and cases. Bribe officials, lay low, pay a lawyer or fixer, order crew or serve jail days.",
    ],
  },
];

const LOSSES = [
  "A rival holds 70.0% of city control for 10 days.",
  "Collapse: 10 days in a row with no businesses, no districts and under $1,000.00 cash.",
  "30 days served in jail inside one run.",
];

/** In-game help and controls. Every line describes behaviour that exists in this build. */
export function HelpPage() {
  const navigate = useNavigate();
  const [phase, setPhase] = useState<Phase>("loading");
  const [view, setView] = useState<DashboardView | null>(null);
  const [needsWorld, setNeedsWorld] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let cancelled = false;
    dashboard()
      .then((state) => {
        if (cancelled) {
          return;
        }
        if (state.kind !== "ready") {
          setNeedsWorld(true);
          setPhase("ready");
          return;
        }
        setView(state.dashboard);
        setError(null);
        setNeedsWorld(false);
        setPhase("ready");
      })
      .catch((cause: unknown) => {
        if (!cancelled) {
          setError(cause instanceof Error ? cause.message : String(cause));
          setPhase("error");
        }
      });
    return () => {
      cancelled = true;
    };
  }, [attempt]);

  const retry = useCallback(() => {
    setView(null);
    setError(null);
    setNeedsWorld(false);
    setPhase("loading");
    setAttempt((count) => count + 1);
  }, []);

  if (needsWorld) {
    return <Navigate to="/" replace />;
  }

  if (phase === "loading") {
    return (
      <div className="flex min-h-screen items-center justify-center bg-void text-[13px] text-ink-2">
        <RefreshCw size={16} className="mr-2 animate-spin" aria-hidden />
        Opening help…
      </div>
    );
  }

  if (phase === "error" || !view) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-void p-6">
        <div className="panel max-w-[460px] p-4" role="alert">
          <h1 className="text-[16px] font-bold text-gold-bright">Help did not load</h1>
          <p className="mt-1.5 text-[12px] leading-[18px] text-ink-2">{error ?? "Unknown error."}</p>
          <button type="button" className="btn btn-gold mt-3 h-[32px] px-3 text-[12px] font-bold" onClick={retry}>
            Try again
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="flex h-full min-h-0 flex-col overflow-hidden bg-void text-ink">
      <DashboardTopNav view={view} activeTab="more" onNotice={() => undefined} />
      <ResourceStrip view={view} />
      <main className="mx-auto flex min-h-0 w-full max-w-[1200px] flex-1 flex-col gap-2.5 overflow-y-auto px-3 py-3 2xl:max-w-[1320px] 2xl:px-4">
        <header className="flex shrink-0 flex-wrap items-center justify-between gap-2">
          <div className="flex min-w-0 items-center gap-2.5">
            <button
              type="button"
              className="icon-btn h-8 w-8"
              aria-label="Back to Empire"
              onClick={() => navigate("/")}
            >
              <ArrowLeft size={16} strokeWidth={1.9} aria-hidden />
            </button>
            <div className="min-w-0">
              <div className="label-caps text-gold">Guide</div>
              <h1 className="mt-1 flex items-center gap-2 text-[22px] font-bold leading-[28px] text-ink">
                <CircleHelp size={20} strokeWidth={2} className="text-crimson-bright" aria-hidden />
                Help &amp; Controls
              </h1>
            </div>
          </div>
          <span className="pill pill-neutral">Day {view.world.day.toLocaleString("en-US")}</span>
        </header>

        <div className="grid gap-2.5 lg:grid-cols-2">
          {CONTROLS.map(({ icon: Icon, title, lines }) => (
            <section key={title} className="panel p-3.5" aria-label={title}>
              <h2 className="flex items-center gap-2 text-[15px] font-bold text-gold">
                <Icon size={16} strokeWidth={1.75} aria-hidden />
                {title}
              </h2>
              <ul className="mt-2 space-y-1.5 text-[12px] leading-[18px] text-ink-2">
                {lines.map((line) => (
                  <li key={line} className="flex gap-2">
                    <span className="mt-[7px] h-1.5 w-1.5 shrink-0 rounded-full bg-gold" aria-hidden />
                    <span>{line}</span>
                  </li>
                ))}
              </ul>
            </section>
          ))}

          <section className="panel p-3.5 lg:col-span-2" aria-label="How a run ends">
            <h2 className="text-[15px] font-bold text-gold">How a Run Is Lost</h2>
            <ul className="mt-2 grid gap-1.5 text-[12px] leading-[18px] text-ink-2 md:grid-cols-3">
              {LOSSES.map((line) => (
                <li key={line} className="rounded-[5px] border border-line-subtle bg-inset/50 px-2.5 py-2">
                  {line}
                </li>
              ))}
            </ul>
            <p className="mt-2 text-[11.5px] leading-[16px] text-ink-2">
              A lost run freezes the world and shows the end screen with score, rank, legacy and New game. Winning
              Boss of the City or City Sovereign does not end the run.
            </p>
          </section>
        </div>
      </main>
    </div>
  );
}
