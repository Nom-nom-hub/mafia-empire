import { Database, ListChecks, Server } from "lucide-react";
import type { ReactNode } from "react";

import type { AppInfo, SqliteProbe } from "../../lib/ipc";

export type LoadPhase = "loading" | "ready" | "error";

export interface RightSidebarProps {
  runtime: boolean;
  phase: LoadPhase;
  info: AppInfo | null;
  proof: SqliteProbe | null;
  health: string | null;
  error: string | null;
}

function Row({ label, value, valueClass }: { label: string; value: ReactNode; valueClass?: string }) {
  return (
    <div className="flex items-center justify-between gap-3 py-[5px]">
      <span className="text-[12.5px] text-ink-2">{label}</span>
      <span className={`tabular text-right text-[12.5px] font-semibold text-ink ${valueClass ?? ""}`}>
        {value}
      </span>
    </div>
  );
}

function ProofPill({ phase, proof }: { phase: LoadPhase; proof: SqliteProbe | null }) {
  if (phase === "loading") {
    return <span className="pill pill-neutral">Running</span>;
  }
  if (phase === "ready" && proof?.integrityOk) {
    return <span className="pill pill-active">Verified</span>;
  }
  return <span className="pill pill-crimson">Not connected</span>;
}

export function RightSidebar({ runtime, phase, info, proof, health, error }: RightSidebarProps) {
  return (
    <aside className="hidden w-[320px] shrink-0 flex-col gap-[10px] overflow-y-auto lg:flex">
      <section className="panel-gradient p-3.5" aria-label="System">
        <div className="mb-1.5 flex items-center justify-between">
          <h2 className="flex items-center gap-1.5 text-[15px] font-bold text-gold">
            <Server size={15} strokeWidth={1.75} aria-hidden />
            System
          </h2>
          <ProofPill phase={phase} proof={proof} />
        </div>
        <div className="divide-y divide-line-subtle">
          <Row label="App version" value={info ? `${info.name} ${info.version}` : "—"} />
          <Row label="Desktop runtime" value={runtime ? "Tauri (connected)" : "Browser preview"} />
          <Row label="IPC health" value={health ?? "—"} />
          <Row label="Protocol / rules" value={info ? `${info.protocolVersion} / ${info.rulesVersion}` : "—"} />
          <Row label="Schema / save" value={info ? `v${info.schemaVersion} / v${info.saveFormatVersion}` : "—"} />
        </div>
        {error ? (
          <p className="mt-2.5 border-t border-line-subtle pt-2.5 text-[11.5px] leading-[16px] text-ink-2" role="note">
            {error}
          </p>
        ) : null}
      </section>

      <section className="panel-gradient p-3.5" aria-label="SQLite store">
        <h2 className="mb-1.5 flex items-center gap-1.5 text-[15px] font-bold text-gold">
          <Database size={15} strokeWidth={1.75} aria-hidden />
          SQLite Store
        </h2>
        <div className="divide-y divide-line-subtle">
          <Row label="Schema version" value={proof ? `v${proof.schemaVersion}` : "—"} />
          <Row label="Save format" value={proof ? `v${proof.saveFormatVersion}` : "—"} />
          <Row label="Save round-trip" value={proof ? (proof.saveRoundtripOk ? "Pass" : "Fail") : "—"} />
          <Row label="Integrity check" value={proof ? (proof.integrityOk ? "Pass" : "Fail") : "—"} />
          <Row label="Saves stored" value={proof ? String(proof.saveCount) : "—"} />
        </div>
      </section>

      <section className="panel-gradient p-3.5" aria-label="Build status">
        <h2 className="mb-2 flex items-center gap-1.5 text-[15px] font-bold text-gold">
          <ListChecks size={15} strokeWidth={1.75} aria-hidden />
          Build Status
        </h2>
        <ul className="space-y-2">
          <li className="flex items-center justify-between gap-2">
            <span className="text-[12.5px] text-ink">Phase 0 · Scaffold &amp; proof</span>
            <span className="pill pill-gold">This build</span>
          </li>
          <li className="flex items-center justify-between gap-2">
            <span className="text-[12.5px] text-ink-2">Phase 1 · Rules core</span>
            <span className="pill pill-neutral">Next</span>
          </li>
          <li className="flex items-center justify-between gap-2">
            <span className="text-[12.5px] text-ink-2">Phase 5 · 42 screens</span>
            <span className="pill pill-neutral">Planned</span>
          </li>
        </ul>
        <p className="mt-2.5 border-t border-line-subtle pt-2.5 text-[11px] leading-[15px] text-ink-3">
          Game panels (Active Events, Your Stats, Global Chat) arrive with the engine and
          the screens. No demo data is shown.
        </p>
      </section>
    </aside>
  );
}
