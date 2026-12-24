import { ArrowLeft, CheckCircle2, Circle, Crown, Gem, ListChecks, Lock, RefreshCw, Star } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Navigate, useNavigate } from "react-router-dom";

import { formatLevelXp } from "../../lib/format";
import { buyCampaignPerk, dashboard, type DashboardView } from "../../lib/ipc";
import { DashboardTopNav } from "./DashboardTopNav";
import { ResourceStrip } from "./ResourceStrip";

type Phase = "loading" | "ready" | "error";

/** Campaign tracks: empire progression (tokens and XP) and every milestone with its real state. */
export function ProgressionPage() {
  const navigate = useNavigate();
  const [phase, setPhase] = useState<Phase>("loading");
  const [view, setView] = useState<DashboardView | null>(null);
  const [needsWorld, setNeedsWorld] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);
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
        Reading campaign tracks…
      </div>
    );
  }

  if (phase === "error" || !view) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-void p-6">
        <div className="panel max-w-[460px] p-4" role="alert">
          <h1 className="text-[16px] font-bold text-gold-bright">Campaign tracks did not load</h1>
          <p className="mt-1.5 text-[12px] leading-[18px] text-ink-2">{error ?? "Unknown error."}</p>
          <button type="button" className="btn btn-gold mt-3 h-[32px] px-3 text-[12px] font-bold" onClick={retry}>
            Try again
          </button>
        </div>
      </div>
    );
  }

  const { progression, character, run } = view;
  const doneCount = run.milestones.filter((milestone) => milestone.completed).length;
  const tokenPct = Math.min(100, Math.max(0, progression.tokensProgressBps / 100));
  const xpPct = Math.min(100, Math.max(0, character.xpProgressBps / 100));
  const branches: string[] = [];
  for (const track of view.campaignTracks) {
    if (!branches.includes(track.branch)) {
      branches.push(track.branch);
    }
  }

  async function buy(perkId: string) {
    setBusyId(perkId);
    try {
      const result = await buyCampaignPerk({ perkId });
      setNotice(result.notice.message);
      const state = await dashboard();
      if (state.kind === "ready") {
        setView(state.dashboard);
      }
    } catch (cause: unknown) {
      setNotice(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusyId(null);
    }
  }

  return (
    <div className="flex h-full min-h-0 flex-col overflow-hidden bg-void text-ink">
      <DashboardTopNav view={view} activeTab="more" onNotice={setNotice} />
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
              <div className="label-caps text-gold">Empire Progression</div>
              <h1 className="mt-1 flex items-center gap-2 text-[22px] font-bold leading-[28px] text-ink">
                <ListChecks size={20} strokeWidth={2} className="text-crimson-bright" aria-hidden />
                Campaign Tracks
              </h1>
            </div>
          </div>
          <span className="pill pill-neutral">Day {view.world.day.toLocaleString("en-US")}</span>
        </header>

        <div className="grid gap-2.5 lg:grid-cols-[300px_minmax(0,1fr)]">
          <section className="panel-gold h-fit p-3.5" aria-label="Progression summary">
            <div className="flex items-start gap-3">
              <div className="flex h-[48px] w-[48px] shrink-0 items-center justify-center rounded-[5px] border border-gold-line bg-[rgba(210,165,72,0.10)]">
                <Crown size={26} strokeWidth={1.75} className="text-gold" aria-hidden />
              </div>
              <div className="min-w-0 flex-1">
                <div className="text-[15px] font-bold leading-tight text-gold-bright">{progression.title}</div>
                <div className="mt-0.5 text-[11px] leading-[15px] text-ink-2">{progression.blurb}</div>
              </div>
            </div>

            <div className="mt-3 space-y-3">
              <div>
                <div className="flex items-center justify-between">
                  <span className="label-caps text-gold">Empire Tokens</span>
                  <span className="tabular text-[11.5px] font-semibold text-gold-bright">
                    {progression.tokensDisplay}
                  </span>
                </div>
                <div
                  className="mt-1 h-[5px] overflow-hidden rounded-full bg-[rgba(210,165,72,0.16)]"
                  role="progressbar"
                  aria-label="Empire Tokens progress"
                  aria-valuemin={0}
                  aria-valuemax={100}
                  aria-valuenow={Math.round(tokenPct)}
                >
                  <span className="block h-full rounded-full bg-gold" style={{ width: `${tokenPct}%` }} />
                </div>
                <p className="mt-1 text-[11px] leading-[15px] text-ink-3">
                  Tokens are earned by playing. Current balance {view.resources.tokensDisplay}.
                </p>
              </div>

              <div>
                <div className="flex items-center justify-between">
                  <span className="label-caps text-gold">Level {character.level} progress</span>
                  <span className="tabular text-[11.5px] font-semibold text-ink">
                    {formatLevelXp(character.xp, character.xpForNextLevel)}
                  </span>
                </div>
                <div
                  className="progress mt-1 h-[5px]"
                  role="progressbar"
                  aria-label="Experience progress"
                  aria-valuemin={0}
                  aria-valuemax={100}
                  aria-valuenow={Math.round(xpPct)}
                >
                  <span style={{ width: `${xpPct}%` }} />
                </div>
                <p className="mt-1 text-[11px] leading-[15px] text-ink-3">
                  Rank {character.rankName} · Level {character.level} ·{" "}
                  {character.nextRankName
                    ? `next rank ${character.nextRankName}.`
                    : "top rank reached."}
                </p>
              </div>

              <div className="flex items-center gap-2 rounded-[5px] border border-gold-line bg-[rgba(210,165,72,0.07)] px-2.5 py-2">
                <Star size={14} className="shrink-0 text-gold" aria-hidden />
                <span className="text-[11.5px] text-ink-2">Respect</span>
                <span className="tabular ml-auto text-[12px] font-bold text-gold-bright">
                  {view.resources.respectDisplay}
                </span>
              </div>
            </div>
          </section>

          <div className="flex min-w-0 flex-col gap-2.5">
          <section className="panel p-3.5" aria-label="Permanent perks">
            <div className="flex flex-wrap items-center gap-2">
              <Gem size={16} strokeWidth={2} className="text-cyan" aria-hidden />
              <h2 className="text-[15px] font-bold text-gold">Permanent Perks</h2>
              <span className="pill pill-neutral ml-auto">
                {view.campaignTracks.filter((track) => track.owned).length}/{view.campaignTracks.length} owned
              </span>
            </div>
            <p className="mt-1 text-[12px] leading-[17px] text-ink-2">
              Spend Empire Tokens on permanent perks. Tokens come only from play and are never bought. You have{" "}
              <span className="font-semibold text-ink">{view.resources.tokensDisplay}</span>.
            </p>
            <div className="mt-2.5 space-y-3">
              {branches.map((branch) => (
                <section key={branch} aria-label={`${branch} track`}>
                  <h4 className="label-caps text-gold">
                    {view.campaignTracks.find((track) => track.branch === branch)?.branchLabel ?? branch}
                  </h4>
                  <div className="mt-1.5 grid gap-1.5 md:grid-cols-2">
                    {view.campaignTracks
                      .filter((track) => track.branch === branch)
                      .map((track) => (
                        <article
                          key={track.id}
                          className={`rounded-[6px] border p-2.5 ${
                            track.owned
                              ? "border-gold-line bg-[rgba(210,165,72,0.08)]"
                              : "border-line bg-inset/50"
                          }`}
                        >
                          <div className="flex items-start gap-2">
                            <span className="min-w-0 flex-1 text-[12.5px] font-semibold text-ink">
                              {track.name}
                            </span>
                            {track.owned ? (
                              <span className="inline-flex items-center gap-1 text-[10.5px] font-semibold text-gold-bright">
                                <CheckCircle2 size={12} aria-hidden />
                                Owned
                              </span>
                            ) : null}
                          </div>
                          <p className="mt-0.5 text-[11px] leading-[15px] text-ink-2">{track.description}</p>
                          <p className="mt-1 text-[11px] font-semibold text-gold-bright">{track.effectLabel}</p>
                          {!track.owned ? (
                            <div className="mt-2 flex items-center gap-2">
                              <span className="tabular text-[11px] text-ink-2">{track.costDisplay}</span>
                              <button
                                type="button"
                                className="btn btn-gold ml-auto h-[26px] px-2.5 text-[11px]"
                                disabled={!track.available || busyId === track.id}
                                title={track.available ? `Buy ${track.name}` : track.lockReason ?? "Locked"}
                                onClick={() => void buy(track.id)}
                              >
                                {!track.available ? <Lock size={12} aria-hidden /> : null}
                                {busyId === track.id ? "Buying…" : track.available ? "Buy" : "Locked"}
                              </button>
                            </div>
                          ) : null}
                          {!track.owned && !track.available && track.lockReason ? (
                            <p className="mt-1 text-[10.5px] text-ink-3">{track.lockReason}</p>
                          ) : null}
                        </article>
                      ))}
                  </div>
                </section>
              ))}
            </div>
          </section>

          <section className="panel p-3.5" aria-label="Campaign milestone track">
            <div className="flex flex-wrap items-center gap-2">
              <h2 className="text-[15px] font-bold text-gold">Campaign Milestones</h2>
              <span className="text-[11px] text-ink-3">
                {doneCount}/{run.milestones.length} done
              </span>
              <span className="pill pill-neutral ml-auto">{run.resultLabel}</span>
            </div>
            <p className="mt-1 text-[12px] leading-[17px] text-ink-2">
              Every milestone checks real state once and pays its reward automatically. Boss of the City and City
              Sovereign let the run continue.
            </p>
            <ol className="mt-2.5 space-y-1.5">
              {run.milestones.map((milestone) => (
                <li
                  key={milestone.id}
                  className={`flex items-start gap-2.5 rounded-[5px] border px-2.5 py-2 ${
                    milestone.completed
                      ? "border-gold-line bg-[rgba(210,165,72,0.07)]"
                      : "border-line-subtle bg-inset/50"
                  }`}
                >
                  {milestone.completed ? (
                    <CheckCircle2 size={16} className="mt-0.5 shrink-0 text-gold" aria-hidden />
                  ) : (
                    <Circle size={16} className="mt-0.5 shrink-0 text-ink-3" aria-hidden />
                  )}
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-baseline gap-x-2">
                      <span className="text-[12px] font-semibold text-ink">
                        {milestone.order}. {milestone.title}
                      </span>
                      <span className="text-[10.5px] text-ink-3">{milestone.rewardLabel}</span>
                      {milestone.completed && milestone.completedDay ? (
                        <span className="ml-auto text-[10.5px] font-semibold text-gold-bright">
                          Done day {milestone.completedDay}
                        </span>
                      ) : (
                        <span className="ml-auto text-[10.5px] text-ink-3">Open</span>
                      )}
                    </div>
                    <p className="mt-0.5 text-[11px] leading-[15px] text-ink-2">{milestone.detail}</p>
                  </div>
                </li>
              ))}
            </ol>
          </section>
          </div>
        </div>
      </main>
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
