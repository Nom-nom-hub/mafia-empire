import { ArrowLeft, Clock, RefreshCw, Zap } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Navigate, useNavigate } from "react-router-dom";

import { dashboard, type DashboardView } from "../../lib/ipc";
import { DashboardTopNav } from "./DashboardTopNav";
import { ResourceStrip } from "./ResourceStrip";

type Phase = "loading" | "ready" | "error";

/** How often the live event list refreshes against the engine. */
const REFRESH_MS = 5000;

/** All active world events with their live timers and scope. */
export function EventsPage() {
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

  // Event timers come from the engine at query time. Refresh every 5 seconds,
  // and again the moment the next active event reaches zero, so the page never
  // shows a stale timer or a locally guessed end state.
  useEffect(() => {
    if (phase !== "ready" || !view) {
      return;
    }
    let cancelled = false;
    const refresh = () => {
      dashboard()
        .then((next) => {
          if (cancelled) {
            return;
          }
          if (next.kind !== "ready") {
            setView(null);
            setNeedsWorld(true);
            return;
          }
          setView(next.dashboard);
          setError(null);
        })
        .catch(() => {
          // Keep the last good view; the next refresh tries again.
        });
    };
    const timer = window.setInterval(refresh, REFRESH_MS);
    const remainingMs = view.events
      .filter((event) => event.active)
      .map((event) => Math.max(0, event.endsInSeconds) * 1000);
    const nextExpiryMs = remainingMs.length > 0 ? Math.min(...remainingMs) : null;
    const expiryTimer =
      nextExpiryMs === null ? undefined : window.setTimeout(refresh, nextExpiryMs);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
      if (expiryTimer !== undefined) {
        window.clearTimeout(expiryTimer);
      }
    };
  }, [phase, view]);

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
        Reading world events…
      </div>
    );
  }

  if (phase === "error" || !view) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-void p-6">
        <div className="panel max-w-[460px] p-4" role="alert">
          <h1 className="text-[16px] font-bold text-gold-bright">Events did not load</h1>
          <p className="mt-1.5 text-[12px] leading-[18px] text-ink-2">{error ?? "Unknown error."}</p>
          <button type="button" className="btn btn-gold mt-3 h-[32px] px-3 text-[12px] font-bold" onClick={retry}>
            Try again
          </button>
        </div>
      </div>
    );
  }

  const events = view.events;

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
              <div className="label-caps text-gold">World Events</div>
              <h1 className="mt-1 flex items-center gap-2 text-[22px] font-bold leading-[28px] text-ink">
                <Zap size={20} strokeWidth={2} className="text-crimson-bright" aria-hidden />
                Active Events
              </h1>
            </div>
          </div>
          <span className="pill pill-neutral">Day {view.world.day.toLocaleString("en-US")}</span>
        </header>

        <section className="panel p-3.5" aria-label="Event list">
          <p className="text-[12px] leading-[17px] text-ink-2">
            {events.length === 0
              ? "No active events in this world."
              : `${events.length} ${events.length === 1 ? "event is" : "events are"} running in ${view.world.cityName}. Timers use world time.`}
          </p>
          {events.length > 0 ? (
            <ul className="mt-3 grid gap-2.5 lg:grid-cols-2">
              {events.map((event) => (
                <li
                  key={event.id}
                  className="flex gap-3 rounded-[6px] border border-line-subtle bg-inset/60 p-2.5"
                  aria-label={`Event: ${event.title}`}
                >
                  <img
                    src={`/assets/event-${event.thumbnailId}.jpg`}
                    alt=""
                    className="h-[76px] w-[112px] shrink-0 rounded-[4px] border border-line object-cover"
                  />
                  <div className="min-w-0 flex-1">
                    <div className="flex items-start gap-2">
                      <h2
                        className={`min-w-0 text-[14px] font-bold leading-[19px] ${
                          event.style === "crimson" ? "text-crimson-text" : "text-gold-bright"
                        }`}
                      >
                        {event.title}
                      </h2>
                      <span className={event.active ? "pill pill-active ml-auto" : "pill pill-neutral ml-auto"}>
                        {event.active ? "Active" : "Ended"}
                      </span>
                    </div>
                    <p className="mt-1 text-[12px] leading-[17px] text-ink-2">{event.description}</p>
                    <div className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-ink-3">
                      <span className="inline-flex items-center gap-1 font-semibold text-ink-2">
                        <Clock size={12} strokeWidth={2} aria-hidden />
                        {event.endsInDisplay}
                      </span>
                      <span>{event.scopeLabel}</span>
                    </div>
                  </div>
                </li>
              ))}
            </ul>
          ) : null}
        </section>
      </main>
    </div>
  );
}
