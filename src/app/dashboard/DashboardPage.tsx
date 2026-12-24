import { CircleAlert, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";

import {
  acknowledgeCelebration,
  createSoloWorld,
  dashboard,
  newGame,
  type CreateWorldRequest,
  type DashboardState,
} from "../../lib/ipc";
import { CreateWorldPage } from "./CreateWorldPage";
import { Dashboard } from "./Dashboard";
import { DashboardTopNav } from "./DashboardTopNav";
import { EndScreen } from "./EndScreen";
import { MilestoneCard } from "./MilestoneCard";
import { ResourceStrip } from "./ResourceStrip";
import { useNotice } from "./useNotice";

/** How often the live dashboard refreshes against the engine. */
const REFRESH_MS = 5000;

type Phase = "loading" | "ready" | "error";

/** Dashboard route: one engine call on mount, then the live screen or creation. */
export function DashboardPage() {
  const [phase, setPhase] = useState<Phase>("loading");
  const [state, setState] = useState<DashboardState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [createError, setCreateError] = useState<string | null>(null);
  const [newGameBusy, setNewGameBusy] = useState(false);
  const [newGameError, setNewGameError] = useState<string | null>(null);
  const [continueBusy, setContinueBusy] = useState(false);
  const [continueError, setContinueError] = useState<string | null>(null);
  const [notice, setNotice] = useNotice();
  const [attempt, setAttempt] = useState(0);
  const ready = state?.kind === "ready";

  useEffect(() => {
    let cancelled = false;
    dashboard()
      .then((next) => {
        if (cancelled) {
          return;
        }
        setState(next);
        setError(null);
        setPhase("ready");
      })
      .catch((cause: unknown) => {
        if (cancelled) {
          return;
        }
        setState(null);
        setError(cause instanceof Error ? cause.message : String(cause));
        setPhase("error");
      });
    return () => {
      cancelled = true;
    };
  }, [attempt]);

  // Live tick indicator: refresh the engine view every 5 seconds while the
  // world is open. The engine advances ticks against the real clock.
  useEffect(() => {
    if (!ready) {
      return;
    }
    let cancelled = false;
    const timer = window.setInterval(() => {
      dashboard()
        .then((next) => {
          if (!cancelled) {
            setState(next);
          }
        })
        .catch(() => {
          // Keep the last good view; the next refresh tries again.
        });
    }, REFRESH_MS);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [ready]);

  const retry = useCallback(() => {
    setState(null);
    setError(null);
    setPhase("loading");
    setAttempt((count) => count + 1);
  }, []);

  const refresh = useCallback(() => {
    dashboard()
      .then((next) => {
        setState(next);
      })
      .catch((cause: unknown) => {
        setNotice(cause instanceof Error ? cause.message : String(cause));
      });
  }, [setNotice]);

  const create = useCallback(
    (request: CreateWorldRequest) => {
      setBusy(true);
      setCreateError(null);
      createSoloWorld(request)
        .then((next) => {
          setState(next);
          setCreateError(null);
        })
        .catch((cause: unknown) => {
          setCreateError(cause instanceof Error ? cause.message : String(cause));
        })
        .finally(() => setBusy(false));
    },
    [],
  );

  const startNewGame = useCallback(
    (sameSeed: boolean) => {
      setNewGameBusy(true);
      setNewGameError(null);
      newGame({ sameSeed })
        .then((next) => {
          setState(next);
          setNewGameError(null);
          setNotice(
            sameSeed
              ? "New run started on the same seed. Legacy kept."
              : "New run started on a new seed. Legacy kept.",
          );
        })
        .catch((cause: unknown) => {
          setNewGameError(cause instanceof Error ? cause.message : String(cause));
        })
        .finally(() => setNewGameBusy(false));
    },
    [setNotice],
  );

  const continueRun = useCallback(() => {
    const milestoneId = state?.kind === "ready" ? state.dashboard.run.celebration?.id : undefined;
    setContinueBusy(true);
    setContinueError(null);
    acknowledgeCelebration(milestoneId ? { milestoneId } : {})
      .then((next) => {
        setState(next);
        setContinueError(null);
      })
      .catch((cause: unknown) => {
        setContinueError(cause instanceof Error ? cause.message : String(cause));
      })
      .finally(() => setContinueBusy(false));
  }, [state]);

  if (phase === "loading") {
    return (
      <div className="flex h-full items-center justify-center bg-void" role="status" aria-live="polite">
        <div className="flex flex-col items-center gap-2.5">
          <RefreshCw size={22} className="animate-spin text-gold" aria-hidden />
          <span className="text-[13px] text-ink-2">Loading your world…</span>
        </div>
      </div>
    );
  }

  if (phase === "error" && error) {
    return (
      <div className="flex h-full items-center justify-center bg-void px-6">
        <div className="panel w-full max-w-[560px] p-5" role="alert">
          <div className="flex items-start gap-3">
            <CircleAlert size={20} className="mt-0.5 shrink-0 text-crimson-bright" aria-hidden />
            <div>
              <h1 className="text-[16px] font-bold text-ink">We could not open your world</h1>
              <p className="mt-1.5 text-[12.5px] leading-[18px] text-ink-2">{error}</p>
              <button type="button" className="btn btn-secondary mt-3.5" onClick={retry}>
                <RefreshCw size={14} strokeWidth={2} aria-hidden />
                Try again
              </button>
            </div>
          </div>
        </div>
      </div>
    );
  }

  if (!state) {
    return null;
  }

  if (state.kind === "needsWorld") {
    return (
      <div className="flex h-full min-w-0 flex-col overflow-hidden bg-void">
        <CreateWorldPage creation={state.creation} busy={busy} error={createError} onCreate={create} />
      </div>
    );
  }

  return (
    <div className="flex h-full min-w-0 flex-col overflow-hidden bg-void">
      <DashboardTopNav view={state.dashboard} activeTab="home" onNotice={setNotice} />
      <ResourceStrip view={state.dashboard} />
      <Dashboard
        view={state.dashboard}
        load={state.load}
        onNotice={setNotice}
        onRefresh={refresh}
      />
      {state.dashboard.run.ended && state.dashboard.run.end ? (
        <EndScreen
          run={state.dashboard.run}
          busy={newGameBusy}
          error={newGameError}
          onNewGame={startNewGame}
        />
      ) : state.dashboard.run.celebration ? (
        <MilestoneCard
          run={state.dashboard.run}
          busy={continueBusy}
          error={continueError}
          onContinue={continueRun}
        />
      ) : null}
      {notice ? (
        <div
          className="panel fixed bottom-4 right-4 z-40 max-w-[360px] px-3.5 py-2.5 text-[12px] leading-[17px] text-ink shadow-lg"
          role="status"
        >
          {notice}
        </div>
      ) : null}
    </div>
  );
}
