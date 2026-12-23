import { CircleAlert, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";

import {
  createSoloWorld,
  dashboard,
  type CreateWorldRequest,
  type DashboardState,
} from "../../lib/ipc";
import { CreateWorldPage } from "./CreateWorldPage";
import { Dashboard } from "./Dashboard";
import { DashboardTopNav } from "./DashboardTopNav";
import { ResourceStrip } from "./ResourceStrip";

type Phase = "loading" | "ready" | "error";

/** Dashboard route: one engine call on mount, then the live screen or creation. */
export function DashboardPage() {
  const [phase, setPhase] = useState<Phase>("loading");
  const [state, setState] = useState<DashboardState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [createError, setCreateError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);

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

  useEffect(() => {
    if (!notice) {
      return;
    }
    const timer = window.setTimeout(() => setNotice(null), 4500);
    return () => window.clearTimeout(timer);
  }, [notice]);

  const retry = useCallback(() => {
    setState(null);
    setError(null);
    setPhase("loading");
    setAttempt((count) => count + 1);
  }, []);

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
      <DashboardTopNav view={state.dashboard} onNotice={setNotice} />
      <ResourceStrip view={state.dashboard} onNotice={setNotice} />
      <Dashboard view={state.dashboard} load={state.load} onNotice={setNotice} />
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
