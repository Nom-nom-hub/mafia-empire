import { ArrowRight, Swords } from "lucide-react";

import type { RivalView } from "../../lib/ipc";

function stanceTone(stance: string): string {
  if (stance === "hostile") {
    return "pill-crimson";
  }
  if (stance === "wary") {
    return "pill-gold";
  }
  return "pill-neutral";
}

/** Small colour swatch for a rival crest. */
export function RivalCrest({ color, size = 16 }: { color: string; size?: number }) {
  return (
    <span
      className="inline-block shrink-0 rounded-[3px] border border-[rgba(255,255,255,0.22)] shadow-[0_0_0_1px_rgba(0,0,0,0.45)]"
      style={{ width: size, height: size, backgroundColor: color }}
      aria-hidden
    />
  );
}

export interface RivalsPanelProps {
  rivals: RivalView[];
  /** When supplied, each rival gets a "Press rival" button that calls this. */
  onPress?: (rival: RivalView) => void;
  onOpenWars?: () => void;
  highlightRivalId?: string | null;
}

/** Compact rival roster: crest, temperament, holdings, treasury and stance. */
export function RivalsPanel({ rivals, onPress, onOpenWars, highlightRivalId }: RivalsPanelProps) {
  return (
    <section className="panel p-3.5" aria-label="Rivals">
      <div className="flex items-center justify-between gap-2">
        <h2 className="flex items-center gap-1.5 text-[13px] font-bold text-gold">
          <Swords size={14} strokeWidth={2} aria-hidden />
          Rivals
        </h2>
        {onOpenWars ? (
          <button type="button" className="link-gold inline-flex items-center gap-1 text-[11px]" onClick={onOpenWars}>
            Open Wars
            <ArrowRight size={11} strokeWidth={2} aria-hidden />
          </button>
        ) : null}
      </div>
      {rivals.length === 0 ? (
        <p className="mt-1.5 text-[11.5px] text-ink-3">No rival crews are active in this city yet.</p>
      ) : (
        <ul className="mt-2 space-y-2">
          {rivals.map((rival) => {
            const held = rival.ownedDistrictNames.length > 0 ? rival.ownedDistrictNames.join(", ") : "no districts";
            const highlighted = highlightRivalId === rival.id;
            return (
              <li
                key={rival.id}
                aria-label={`Rival: ${rival.name}`}
                className={`rounded-[5px] border px-2.5 py-2 ${
                  highlighted
                    ? "border-gold-line bg-[rgba(210,165,72,0.10)]"
                    : "border-line-subtle bg-inset/70"
                }`}
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="flex min-w-0 items-center gap-1.5">
                    <RivalCrest color={rival.crestColor} size={15} />
                    <span className="truncate text-[11.5px] font-semibold text-ink" title={rival.name}>
                      {rival.name}
                    </span>
                  </div>
                  <span className={`pill shrink-0 ${stanceTone(rival.stance)}`}>{rival.stanceLabel}</span>
                </div>
                <div className="mt-1 flex flex-wrap items-center gap-1">
                  <span className="pill pill-neutral">{rival.temperamentLabel}</span>
                  {rival.pressed ? (
                    <span className="pill pill-crimson">Pressed · {rival.pressedDaysLeft}d left</span>
                  ) : null}
                </div>
                <div className="mt-1 flex items-start justify-between gap-2 text-[10.5px] text-ink-3">
                  <span className="min-w-0 truncate" title={held}>
                    {rival.districtsHeld} {rival.districtsHeld === 1 ? "district" : "districts"} · {held}
                  </span>
                  <span className="tabular shrink-0 font-semibold text-ink-2" title="Rival cash pool">
                    Cash {rival.treasuryDisplay}
                  </span>
                </div>
                <p className="mt-0.5 truncate text-[10px] leading-[13px] text-ink-3" title={rival.businessesSummary}>
                  {rival.businessesOwned} {rival.businessesOwned === 1 ? "business" : "businesses"} ·{" "}
                  {rival.businessesSummary}
                </p>
                <p
                  className={`mt-0.5 line-clamp-1 text-[10px] leading-[13px] ${
                    rival.lastRaidOutcome === "lost"
                      ? "font-semibold text-crimson-text"
                      : "text-ink-3"
                  }`}
                  title={rival.lastRaidReason ?? undefined}
                >
                  {rival.lastRaidOutcomeLabel
                    ? `Last raid: ${rival.lastRaidOutcomeLabel} · ${rival.lastRaidDistrictName ?? "district"} · ${rival.lastRaidTimeLabel ?? "recently"}`
                    : "Last raid: none yet"}
                </p>
                <p className="mt-1 line-clamp-2 text-[10.5px] leading-[14px] text-ink-3">{rival.stanceDetail}</p>
                <p className="mt-0.5 text-[10px] leading-[13px] text-ink-3">
                  Prefers {rival.preferredDistrictTypeLabel} · {rival.claimCadenceLabel}
                </p>
                {onPress ? (
                  <div className="mt-1.5 flex items-center justify-between gap-2">
                    {rival.canPress ? (
                      <button
                        type="button"
                        className="btn btn-gold h-[26px] px-2.5 text-[10.5px] font-bold"
                        onClick={() => onPress(rival)}
                      >
                        Press rival
                      </button>
                    ) : (
                      <button
                        type="button"
                        className="btn btn-secondary h-[26px] px-2.5 text-[10.5px]"
                        disabled
                        title={rival.pressBlockReason ?? "This rival cannot be pressed now."}
                      >
                        Press rival
                      </button>
                    )}
                    {!rival.canPress && rival.pressBlockReason ? (
                      <span className="min-w-0 truncate text-right text-[10px] text-ink-3" title={rival.pressBlockReason}>
                        {rival.pressBlockReason}
                      </span>
                    ) : null}
                  </div>
                ) : null}
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
