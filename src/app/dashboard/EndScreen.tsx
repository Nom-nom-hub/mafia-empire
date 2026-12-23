import { RotateCcw, Skull } from "lucide-react";

import type { RunView } from "../../lib/ipc";

export interface EndScreenProps {
  run: RunView;
  busy: boolean;
  error: string | null;
  onNewGame: (sameSeed: boolean) => void;
}

/** Full-screen loss result with score, rank, key numbers and new-game actions. */
export function EndScreen({ run, busy, error, onNewGame }: EndScreenProps) {
  const end = run.end;
  if (!end) {
    return null;
  }
  const total = end.scoreParts.reduce((sum, part) => sum + part.points, 0);

  return (
    <div
      className="fixed inset-0 z-50 overflow-y-auto bg-void"
      role="dialog"
      aria-modal="true"
      aria-label="Run lost"
    >
      <div className="pointer-events-none fixed inset-0 bg-[radial-gradient(circle_at_50%_0%,rgba(210,165,72,0.16),rgba(8,8,10,0)_46%),radial-gradient(circle_at_50%_100%,rgba(178,34,52,0.32),rgba(8,8,10,0)_52%)]" />
      <div className="relative mx-auto flex min-h-full w-full max-w-[1180px] flex-col px-5 py-6">
        <header className="flex flex-wrap items-end justify-between gap-4 border-b border-gold-line pb-4">
          <div className="flex items-center gap-3">
            <span className="flex h-[52px] w-[52px] shrink-0 items-center justify-center rounded-full border border-crimson/70 bg-[rgba(178,34,52,0.2)] text-crimson-text">
              <Skull size={26} strokeWidth={1.75} aria-hidden />
            </span>
            <div>
              <div className="label-caps text-crimson-text">Run lost</div>
              <h1 className="font-display text-[34px] font-bold leading-[38px] text-ink">{end.title}</h1>
            </div>
          </div>
          <div className="text-right">
            <div className="label-caps text-ink-3">Result</div>
            <div className="font-display text-[24px] font-bold leading-[28px] text-crimson-text">
              Defeat
            </div>
          </div>
        </header>

        <div className="mt-5 grid gap-4 lg:grid-cols-[minmax(0,1.15fr)_minmax(0,0.85fr)]">
          <section className="panel border-gold-line p-4" aria-label="What happened">
            <h2 className="text-[15px] font-bold text-gold">What happened</h2>
            <p className="mt-2 text-[13.5px] leading-[21px] text-ink">{end.narrative}</p>
            <dl className="mt-4 grid grid-cols-2 gap-2 sm:grid-cols-3">
              {end.keyNumbers.map((item) => (
                <div
                  key={item.label}
                  className="rounded-[5px] border border-line bg-inset/70 px-2.5 py-2"
                >
                  <dt className="text-[10.5px] font-semibold uppercase tracking-[0.08em] text-ink-3">
                    {item.label}
                  </dt>
                  <dd className="tabular mt-0.5 text-[14px] font-bold text-ink">{item.value}</dd>
                </div>
              ))}
            </dl>
          </section>

          <section className="panel border-gold-line p-4" aria-label="Score and rank">
            <div className="flex items-end justify-between gap-3">
              <div>
                <div className="label-caps text-ink-3">Score</div>
                <div className="tabular font-display text-[38px] font-bold leading-[40px] text-gold-bright">
                  {end.score.toLocaleString("en-US")}
                </div>
              </div>
              <div className="text-right">
                <div className="label-caps text-ink-3">Rank</div>
                <div className="text-[18px] font-bold leading-[22px] text-crimson-text">{end.rank}</div>
              </div>
            </div>
            <ul className="mt-3 divide-y divide-line-subtle">
              {end.scoreParts.map((part) => (
                <li key={part.label} className="flex items-baseline gap-3 py-[5px]">
                  <span className="w-[128px] shrink-0 text-[12px] font-semibold text-ink">
                    {part.label}
                  </span>
                  <span className="min-w-0 flex-1 text-[11px] leading-[15px] text-ink-3">
                    {part.detail}
                  </span>
                  <span
                    className={`tabular shrink-0 text-[12.5px] font-bold ${
                      part.points < 0 ? "text-crimson-text" : "text-gold-bright"
                    }`}
                  >
                    {part.points > 0 ? "+" : ""}
                    {part.points}
                  </span>
                </li>
              ))}
            </ul>
            <div className="mt-1.5 flex items-center justify-between border-t border-line pt-2 text-[11.5px]">
              <span className="text-ink-3">Parts total</span>
              <span className="tabular font-semibold text-ink">{total.toLocaleString("en-US")}</span>
            </div>
          </section>
        </div>

        <section className="panel mt-4 flex flex-wrap items-center justify-between gap-4 border-gold-line p-4">
          <div className="min-w-0">
            <h2 className="text-[13px] font-bold text-gold">Start a new run</h2>
            <p className="mt-0.5 text-[12px] leading-[17px] text-ink-2">
              A fresh city, a clean ledger and your legacy record kept on the profile.
            </p>
            {error ? (
              <p className="mt-1.5 text-[12px] font-semibold text-crimson-text" role="alert">
                {error}
              </p>
            ) : null}
          </div>
          <div className="flex flex-wrap items-center gap-2.5">
            <button
              type="button"
              className="btn btn-secondary"
              disabled={busy}
              onClick={() => onNewGame(true)}
            >
              <RotateCcw size={14} strokeWidth={2} aria-hidden />
              New game · same seed
            </button>
            <button
              type="button"
              className="btn btn-gold"
              disabled={busy}
              onClick={() => onNewGame(false)}
            >
              <RotateCcw size={14} strokeWidth={2} aria-hidden />
              New game · new seed
            </button>
          </div>
        </section>
      </div>
    </div>
  );
}
