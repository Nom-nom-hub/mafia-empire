import { ArrowRight, Crown, ShieldAlert, Star } from "lucide-react";

import type { RunView } from "../../lib/ipc";

export interface MilestoneCardProps {
  run: RunView;
  busy: boolean;
  error: string | null;
  onContinue: () => void;
}

/** Full-screen dark crimson and gold card for Boss of the City and the stretch goal. */
export function MilestoneCard({ run, busy, error, onContinue }: MilestoneCardProps) {
  const card = run.celebration;
  if (!card || run.ended) {
    return null;
  }
  const isBoss = card.id === "boss_city";
  const Icon = isBoss ? Crown : Star;

  return (
    <div
      className="fixed inset-0 z-50 overflow-y-auto bg-void"
      role="dialog"
      aria-modal="true"
      aria-label={card.eyebrow}
    >
      <div className="pointer-events-none fixed inset-0 bg-[radial-gradient(circle_at_50%_0%,rgba(210,165,72,0.2),rgba(8,8,10,0)_48%),radial-gradient(circle_at_50%_100%,rgba(178,34,52,0.38),rgba(8,8,10,0)_56%)]" />
      <div className="relative mx-auto flex min-h-full w-full max-w-[980px] flex-col justify-center px-5 py-8">
        <section className="panel border-gold-line p-5 sm:p-7" aria-label={card.title}>
          <div className="flex flex-wrap items-center gap-3 border-b border-gold-line pb-4">
            <span className="flex h-[58px] w-[58px] shrink-0 items-center justify-center rounded-full border border-gold-line bg-[rgba(210,165,72,0.16)] text-gold-bright">
              <Icon size={30} strokeWidth={1.75} aria-hidden />
            </span>
            <div className="min-w-0">
              <div className="label-caps text-gold">{card.eyebrow}</div>
              <h1 className="font-display text-[34px] font-bold leading-[38px] text-ink sm:text-[40px] sm:leading-[44px]">
                {card.title}
              </h1>
            </div>
            <span className="pill pill-gold ml-auto">Milestone earned</span>
          </div>

          <p className="mt-4 max-w-[760px] text-[14px] leading-[22px] text-ink">{card.narrative}</p>

          <div className="mt-4 grid gap-3 sm:grid-cols-2">
            <div className="rounded-[6px] border border-gold-line bg-[rgba(210,165,72,0.08)] px-3.5 py-3">
              <div className="label-caps text-ink-3">Reward</div>
              <div className="mt-1 text-[15px] font-bold leading-[21px] text-gold-bright">
                {card.rewardLabel}
              </div>
              <p className="mt-1 text-[11.5px] leading-[16px] text-ink-2">
                Paid once, straight into your wallet and reputation. The run goes on.
              </p>
            </div>
            <div className="rounded-[6px] border border-crimson/50 bg-[rgba(178,34,52,0.12)] px-3.5 py-3">
              <div className="label-caps flex items-center gap-1.5 text-crimson-text">
                <ShieldAlert size={13} strokeWidth={2} aria-hidden />
                What changes now
              </div>
              <p className="mt-1 text-[11.5px] leading-[16px] text-ink-2">
                {card.federalLine ??
                  "Your crew grows stronger, and rivals still want every district back."}
              </p>
              <p className="mt-1 text-[11.5px] leading-[16px] text-ink-2">
                Only a collapse, 30 jail days in one run or a rival holding 70.0% for 10 days
                ends the run.
              </p>
            </div>
          </div>

          {error ? (
            <p className="mt-3 text-[12px] font-semibold text-crimson-text" role="alert">
              {error}
            </p>
          ) : null}

          <div className="mt-5 flex flex-wrap items-center gap-3 border-t border-line pt-4">
            <button type="button" className="btn btn-gold" disabled={busy} onClick={onContinue}>
              <ArrowRight size={14} strokeWidth={2} aria-hidden />
              Continue building
            </button>
            <span className="text-[11.5px] leading-[16px] text-ink-3">
              The city is still yours to hold. Rivals can still take districts back.
            </span>
          </div>
        </section>
      </div>
    </div>
  );
}
