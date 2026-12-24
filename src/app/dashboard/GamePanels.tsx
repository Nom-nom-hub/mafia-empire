import {
  ArrowRight,
  CheckCircle2,
  Clock,
  Heart,
  Star,
  Swords,
  X,
  Zap,
} from "lucide-react";
import { useState } from "react";
import { useNavigate } from "react-router-dom";

import {
  bribeOfficial,
  claimDistrict,
  collectIncome,
  guardDistrict,
  startJob,
  upgradeBusiness,
  type DashboardView,
  type NextMoveView,
} from "../../lib/ipc";

export interface NextMovesPanelProps {
  view: DashboardView;
  onNotice: (message: string) => void;
  onRefresh?: () => void;
}

/** The three best things to do right now, plus live return hooks. */
export function NextMovesPanel({ view, onNotice, onRefresh }: NextMovesPanelProps) {
  const navigate = useNavigate();
  const [busyId, setBusyId] = useState<string | null>(null);
  const moves = view.nextMoves.slice(0, 3);
  const hooks = view.returnHooks.slice(0, 4);

  async function runMove(move: NextMoveView) {
    const action = move.action;
    if (!action) {
      navigate(move.route);
      return;
    }
    setBusyId(move.id);
    try {
      let message = `${move.title} done.`;
      switch (action.command) {
        case "start_job": {
          const result = await startJob({ crimeId: action.target });
          message = result.outcome.headline;
          break;
        }
        case "collect_income": {
          const result = await collectIncome({
            targetKind: action.targetKind === "property" ? "property" : "business",
            targetId: action.target,
          });
          message = result.notice.message;
          break;
        }
        case "upgrade_business": {
          const result = await upgradeBusiness({ businessId: action.target });
          message = result.notice.message;
          break;
        }
        case "claim_district": {
          const result = await claimDistrict({ districtId: action.target });
          message = result.notice.message;
          break;
        }
        case "guard_district": {
          const result = await guardDistrict({ districtId: action.target });
          message = result.notice.message;
          break;
        }
        case "bribe_official": {
          const result = await bribeOfficial({ districtId: action.target });
          message = result.notice.message;
          break;
        }
        default:
          navigate(move.route);
          return;
      }
      onNotice(message);
      onRefresh?.();
    } catch (cause: unknown) {
      onNotice(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusyId(null);
    }
  }

  return (
    <section className="panel shrink-0 p-3.5" aria-label="Next moves">
      <div className="flex flex-wrap items-center gap-2">
        <h2 className="flex items-center gap-2 text-[15px] font-bold text-gold">
          <Zap size={16} strokeWidth={2} aria-hidden />
          Next moves
        </h2>
        <span className="text-[11px] text-ink-3">Best value for your time right now</span>
        <span className="pill pill-neutral ml-auto">No dead ends</span>
      </div>

      {moves.length > 0 ? (
        <div className="mt-2.5 grid gap-2 lg:grid-cols-3">
          {moves.map((move) => (
            <article
              key={move.id}
              className="flex min-w-0 flex-col rounded-[6px] border border-line bg-inset/50 p-2.5"
            >
              <div className="flex items-start gap-2">
                <h3 className="min-w-0 flex-1 text-[12.5px] font-bold leading-[17px] text-ink">
                  {move.title}
                </h3>
                <span
                  className={`pill shrink-0 ${
                    move.costsEnergy ? "pill-crimson" : "pill-gold"
                  }`}
                  title={move.costsEnergy ? "Spends energy" : "Costs no energy"}
                >
                  {move.costsEnergy ? "Energy" : "Free"}
                </span>
              </div>
              <p className="mt-1 text-[11.5px] leading-[16px] text-ink-2">{move.detail}</p>
              <div className="mt-2 flex flex-wrap items-center gap-x-2 gap-y-1 text-[10.5px] text-ink-3">
                <span className="font-semibold text-gold-bright">{move.valueLabel}</span>
                <span aria-hidden>·</span>
                <span className="inline-flex items-center gap-1">
                  <Clock size={11} aria-hidden />
                  {move.timeLabel}
                </span>
              </div>
              <button
                type="button"
                className={`mt-2.5 h-[30px] w-full text-[11.5px] ${
                  move.costsEnergy ? "btn btn-primary" : "btn btn-gold"
                }`}
                disabled={busyId === move.id}
                title={move.action ? `Do: ${move.title}` : `Open ${move.title}`}
                onClick={() => void runMove(move)}
              >
                {busyId === move.id ? "Working…" : move.action ? "Do it now" : "Open"}
                <ArrowRight size={13} strokeWidth={2} aria-hidden />
              </button>
            </article>
          ))}
        </div>
      ) : (
        <p className="mt-2 text-[12px] text-ink-2">No moves are open yet. Play a job to start your night.</p>
      )}

      {hooks.length > 0 ? (
        <ul className="mt-2.5 grid gap-1.5 md:grid-cols-2" aria-label="Return hooks">
          {hooks.map((hook) => (
            <li
              key={hook.id}
              className={`flex items-start gap-2 rounded-[5px] border px-2.5 py-1.5 text-[11px] leading-[15px] ${
                hook.ready
                  ? "border-gold-line bg-[rgba(210,165,72,0.08)]"
                  : "border-line-subtle bg-inset/40"
              }`}
            >
              <span
                className={`mt-1 h-1.5 w-1.5 shrink-0 rounded-full ${
                  hook.ready ? "bg-gold" : "bg-ink-3"
                }`}
                aria-hidden
              />
              <span className="min-w-0 flex-1">
                <span className="block font-semibold text-ink">{hook.title}</span>
                <span className="block text-ink-2">{hook.detail}</span>
              </span>
              <span className="tabular shrink-0 font-semibold text-gold-bright">{hook.timeLabel}</span>
            </li>
          ))}
        </ul>
      ) : null}
    </section>
  );
}

function DialogFrame({
  title,
  icon,
  onClose,
  children,
}: {
  title: string;
  icon: React.ReactNode;
  onClose: () => void;
  children: React.ReactNode;
}) {
  return (
    <div
      className="fixed inset-0 z-40 flex items-center justify-center bg-[rgba(4,4,6,0.78)] p-4"
      role="dialog"
      aria-modal="true"
      aria-label={title}
    >
      <div className="panel max-h-[86vh] w-full max-w-[560px] overflow-y-auto border-gold-line p-4">
        <div className="flex items-center gap-2">
          {icon}
          <h3 className="text-[16px] font-bold text-gold">{title}</h3>
          <button
            type="button"
            className="btn btn-secondary ml-auto h-[26px] w-[28px] px-0"
            aria-label={`Close ${title}`}
            title="Close"
            onClick={onClose}
          >
            <X size={14} aria-hidden />
          </button>
        </div>
        {children}
      </div>
    </div>
  );
}

export function RespectDialog({
  view,
  onClose,
}: {
  view: DashboardView;
  onClose: () => void;
}) {
  const navigate = useNavigate();
  const panel = view.respectPanel;
  return (
    <DialogFrame
      title="How to earn respect"
      icon={<Star size={17} className="text-gold" aria-hidden />}
      onClose={onClose}
    >
      <p className="mt-2 text-[12px] leading-[17px] text-ink-2">
        Respect is earned by crimes, wars and districts held. It gates war declarations and rank,
        and makes rivals accept a truce sooner.
      </p>
      <div className="mt-2 rounded-[6px] border border-gold-line bg-[rgba(210,165,72,0.08)] px-3 py-2 text-[12px]">
        <span className="font-semibold text-gold-bright">Your respect: {panel.respect}</span>
        <span className="ml-2 text-ink-2">{panel.nextGoalLabel}</span>
      </div>
      <ul className="mt-2.5 space-y-1.5">
        {panel.howTo.map((line) => (
          <li key={line} className="flex items-start gap-2 text-[11.5px] leading-[16px] text-ink-2">
            <CheckCircle2 size={13} className="mt-0.5 shrink-0 text-gold" aria-hidden />
            <span>{line}</span>
          </li>
        ))}
      </ul>
      <h4 className="mt-3 flex items-center gap-1.5 text-[12px] font-semibold text-ink">
        <Swords size={13} className="text-ink-2" aria-hidden />
        Standing against the five rivals
      </h4>
      <table className="mt-1.5 w-full border-collapse text-[11.5px]">
        <thead>
          <tr className="text-left text-[10.5px] uppercase tracking-wide text-ink-3">
            <th className="py-1 pr-2 font-semibold">Rival</th>
            <th className="py-1 pr-2 font-semibold">City share</th>
            <th className="py-1 pr-2 font-semibold">Their respect</th>
            <th className="py-1 font-semibold">Standing</th>
          </tr>
        </thead>
        <tbody>
          {panel.standing.map((row) => (
            <tr key={row.rivalId} className="border-t border-line-subtle">
              <td className="py-1.5 pr-2 font-semibold text-ink">{row.rivalName}</td>
              <td className="tabular py-1.5 pr-2 text-ink-2">{row.shareDisplay}</td>
              <td className="tabular py-1.5 pr-2 text-ink-2">{row.rivalRespect}</td>
              <td className="py-1.5 font-semibold text-gold-bright">{row.standing}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <div className="mt-3 flex justify-end">
        <button
          type="button"
          className="btn btn-gold h-[30px] px-3 text-[11.5px] font-bold"
          title="Open the Wars screen"
          onClick={() => {
            onClose();
            navigate("/wars");
          }}
        >
          Go to Wars
          <ArrowRight size={13} strokeWidth={2} aria-hidden />
        </button>
      </div>
    </DialogFrame>
  );
}

export function LoyaltyDialog({
  view,
  onClose,
}: {
  view: DashboardView;
  onClose: () => void;
}) {
  const navigate = useNavigate();
  const panel = view.loyaltyPanel;
  return (
    <DialogFrame
      title="Crew loyalty"
      icon={<Heart size={17} className="text-crimson-bright" aria-hidden />}
      onClose={onClose}
    >
      <p className="mt-2 text-[12px] leading-[17px] text-ink-2">
        Loyalty is crew confidence. It rises with wages paid on time, wins and shares, and falls
        with unpaid wages, losses and jail. Low loyalty makes a crew member refuse orders or leak
        to the police.
      </p>
      <div className="mt-2 rounded-[6px] border border-crimson/40 bg-[rgba(178,34,52,0.10)] px-3 py-2 text-[12px]">
        <span className="font-semibold text-crimson-text">
          {panel.overallDisplay} · {panel.state}
        </span>
        <span className="ml-2 text-ink-2">{panel.note}</span>
      </div>
      {panel.members.length > 0 ? (
        <ul className="mt-2.5 space-y-1.5">
          {panel.members.map((member) => (
            <li
              key={`${member.role}-${member.name}`}
              className="rounded-[5px] border border-line-subtle bg-inset/40 px-2.5 py-1.5"
            >
              <div className="flex items-baseline gap-2">
                <span className="min-w-0 flex-1 truncate text-[12px] font-semibold text-ink">
                  {member.name}
                </span>
                <span className="text-[10.5px] text-ink-3">{member.role}</span>
                <span className="tabular text-[11.5px] font-semibold text-gold-bright">
                  {member.loyaltyDisplay} · {member.state}
                </span>
              </div>
              <p className="mt-0.5 text-[10.5px] leading-[14px] text-ink-2">{member.note}</p>
            </li>
          ))}
        </ul>
      ) : (
        <p className="mt-2 text-[11.5px] text-ink-2">
          No helpers or crew members yet. Hire a helper on the Crew screen to build your crew.
        </p>
      )}
      <div className="mt-3 flex justify-end">
        <button
          type="button"
          className="btn btn-gold h-[30px] px-3 text-[11.5px] font-bold"
          title="Open the Crew screen"
          onClick={() => {
            onClose();
            navigate("/crew");
          }}
        >
          Go to Crew
          <ArrowRight size={13} strokeWidth={2} aria-hidden />
        </button>
      </div>
    </DialogFrame>
  );
}
