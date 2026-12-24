import { CheckCircle2, CircleAlert, Database, Palette, RefreshCw, Type } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";

import {
  appHealth,
  appVersion,
  dashboard,
  isTauriRuntime,
  sqliteProof,
  type AppInfo,
  type DashboardView,
  type SqliteProbe,
} from "../lib/ipc";
import { DashboardTopNav } from "./dashboard/DashboardTopNav";
import { ResourceStrip } from "./dashboard/ResourceStrip";

type LoadPhase = "loading" | "ready" | "error";

const NOT_CONNECTED_MESSAGE =
  "Desktop shell not detected. Run `npm run tauri:dev` on Windows, or run `cargo run -p me-app --bin me-simctl -- prove` on any OS.";

const SWATCH_GROUPS: { title: string; swatches: { name: string; hex: string }[] }[] = [
  {
    title: "Surfaces and lines",
    swatches: [
      { name: "--bg-void", hex: "#050506" },
      { name: "--bg-base", hex: "#0A0A0C" },
      { name: "--bg-nav", hex: "#0B0B0D" },
      { name: "--bg-panel", hex: "#0F0F12" },
      { name: "--bg-panel-raised", hex: "#16161A" },
      { name: "--bg-inset", hex: "#08080A" },
      { name: "--line", hex: "#26262B" },
      { name: "--line-gold", hex: "#6B5124" },
    ],
  },
  {
    title: "Signal and resources",
    swatches: [
      { name: "--crimson-600", hex: "#8F1422" },
      { name: "--crimson-500", hex: "#C21A2C" },
      { name: "--crimson-400", hex: "#E0243A" },
      { name: "--crimson-text", hex: "#F0465A" },
      { name: "--gold-500", hex: "#D2A548" },
      { name: "--gold-400", hex: "#E9C572" },
      { name: "--cash", hex: "#4ED27A" },
      { name: "--green-600", hex: "#2F9E57" },
      { name: "--cyan", hex: "#45C6E8" },
      { name: "--rank", hex: "#B45CF0" },
    ],
  },
  {
    title: "Text and gradient base",
    swatches: [
      { name: "--text-primary", hex: "#F3F1EC" },
      { name: "--text-label", hex: "#B9B5AE" },
      { name: "--text-secondary", hex: "#A8A5A0" },
      { name: "--text-muted", hex: "#74727A" },
      { name: "--burgundy-900", hex: "#2B0E17" },
    ],
  },
];

function ProofRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex items-center justify-between gap-4 py-[6px]">
      <span className="text-[12.5px] text-ink-2">{label}</span>
      <span className="tabular max-w-[70%] truncate text-right font-mono text-[12px] font-medium text-ink" title={value}>
        {value}
      </span>
    </div>
  );
}

export function SystemPage() {
  const navigate = useNavigate();
  const [runtime] = useState<boolean>(() => isTauriRuntime());
  const [attempt, setAttempt] = useState(0);
  const [phase, setPhase] = useState<LoadPhase>(() => (isTauriRuntime() ? "loading" : "error"));
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [health, setHealth] = useState<string | null>(null);
  const [proof, setProof] = useState<SqliteProbe | null>(null);
  const [proofError, setProofError] = useState<string | null>(() =>
    isTauriRuntime() ? null : NOT_CONNECTED_MESSAGE,
  );
  const [view, setView] = useState<DashboardView | null>(null);
  const [viewPhase, setViewPhase] = useState<LoadPhase>("loading");
  const [needsWorld, setNeedsWorld] = useState(false);
  const [dashboardError, setDashboardError] = useState<string | null>(null);

  // Dashboard data is separate from the proof: a dashboard failure never hides
  // the storage proof and never replaces the dashboard error message.
  useEffect(() => {
    let cancelled = false;
    dashboard()
      .then((state) => {
        if (cancelled) {
          return;
        }
        if (state.kind !== "ready") {
          setView(null);
          setNeedsWorld(true);
          setDashboardError(null);
          setViewPhase("ready");
          return;
        }
        setView(state.dashboard);
        setNeedsWorld(false);
        setDashboardError(null);
        setViewPhase("ready");
      })
      .catch((cause: unknown) => {
        if (!cancelled) {
          setView(null);
          setNeedsWorld(false);
          setDashboardError(cause instanceof Error ? cause.message : String(cause));
          setViewPhase("error");
        }
      });
    return () => {
      cancelled = true;
    };
  }, [attempt]);

  // The effect talks to the external system (the Tauri bridge). State changes
  // happen only in the promise callbacks or in the click handler below.
  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }
    let cancelled = false;
    Promise.all([appVersion(), appHealth(), sqliteProof()])
      .then(([nextInfo, nextHealth, nextProof]) => {
        if (cancelled) {
          return;
        }
        setInfo(nextInfo);
        setHealth(nextHealth);
        setProof(nextProof);
        setProofError(null);
        setPhase("ready");
      })
      .catch((cause: unknown) => {
        if (cancelled) {
          return;
        }
        setInfo(null);
        setHealth(null);
        setProof(null);
        setProofError(cause instanceof Error ? cause.message : String(cause));
        setPhase("error");
      });
    return () => {
      cancelled = true;
    };
  }, [attempt]);

  const rerun = useCallback(() => {
    setInfo(null);
    setHealth(null);
    setProof(null);
    setProofError(isTauriRuntime() ? null : NOT_CONNECTED_MESSAGE);
    setPhase(isTauriRuntime() ? "loading" : "error");
    setView(null);
    setViewPhase("loading");
    setNeedsWorld(false);
    setDashboardError(null);
    setAttempt((count) => count + 1);
  }, []);

  const verified = phase === "ready" && proof?.saveRoundtripOk === true && proof.integrityOk === true;
  const framed = view !== null;

  const diagnostics = (
      <main className="mx-auto flex min-h-0 w-full max-w-[1200px] flex-1 flex-col gap-2.5 overflow-y-auto px-3 py-3 2xl:max-w-[1320px] 2xl:px-4">
      <div className="flex flex-col gap-[10px] pb-2">
        {/* Page header */}
        <header className="panel panel-gradient px-4 py-3.5">
          <div className="label-caps text-gold">System Check</div>
          <h1 className="mt-1 font-display text-[28px] font-bold leading-[32px] tracking-[0.005em] text-ink">
            System &amp; Storage
          </h1>
          <p className="mt-1 max-w-[760px] text-[12.5px] leading-[18px] text-ink-2">
            App version, live world data, SQLite proof, design tokens and type scale. Every value
            on this page comes from the running app.
          </p>
        </header>

        {viewPhase === "loading" ? (
          <section
            className="panel flex items-center gap-2.5 px-4 py-3 text-[12.5px] text-ink-2"
            role="status"
            aria-live="polite"
          >
            <RefreshCw size={15} className="animate-spin text-gold" aria-hidden />
            Reading live world data…
          </section>
        ) : null}

        {viewPhase === "error" ? (
          <section className="panel border-crimson/50 px-4 py-3.5" role="alert" aria-label="World data error">
            <div className="flex items-start gap-2.5">
              <CircleAlert size={17} className="mt-0.5 shrink-0 text-crimson-bright" aria-hidden />
              <div className="min-w-0">
                <div className="text-[13px] font-semibold text-ink">Live world data did not load</div>
                <p className="mt-1 text-[12px] leading-[18px] text-ink-2">
                  {dashboardError ?? "Unknown error."}
                </p>
                <p className="mt-1.5 text-[11.5px] leading-[16px] text-ink-3">
                  The SQLite proof, runtime details and diagnostics below still run without the live
                  dashboard.
                </p>
                <div className="mt-2 flex flex-wrap gap-2">
                  <button
                    type="button"
                    className="btn btn-secondary h-[30px] px-3 text-[12px]"
                    onClick={rerun}
                  >
                    Try again
                  </button>
                  <button
                    type="button"
                    className="btn btn-secondary h-[30px] px-3 text-[12px]"
                    onClick={() => navigate("/")}
                  >
                    Back to Empire
                  </button>
                </div>
              </div>
            </div>
          </section>
        ) : null}

        {needsWorld && viewPhase === "ready" ? (
          <section className="panel px-4 py-3.5" role="status" aria-label="No world yet">
            <div className="flex flex-wrap items-center gap-3">
              <div className="min-w-0 flex-1">
                <div className="text-[13px] font-semibold text-ink">No world exists yet</div>
                <p className="mt-1 text-[12px] leading-[18px] text-ink-2">
                  Live dashboard data is not available until you found an empire. The proof and
                  diagnostics below still work.
                </p>
              </div>
              <button
                type="button"
                className="btn btn-gold h-[30px] px-3 text-[12px] font-bold"
                onClick={() => navigate("/")}
              >
                Go to Empire
              </button>
            </div>
          </section>
        ) : null}

        {/* SQLite proof */}
        <section className="panel" aria-label="SQLite proof">
          <div className="flex items-center justify-between gap-3 border-b border-line-subtle px-4 py-3">
            <h2 className="flex items-center gap-2 text-[15px] font-bold text-gold">
              <Database size={16} strokeWidth={1.75} aria-hidden />
              SQLite Proof
            </h2>
            <div className="flex items-center gap-2.5">
              {phase === "loading" ? <span className="pill pill-neutral">Running</span> : null}
              {verified ? (
                <span className="pill pill-active">
                  <CheckCircle2 size={12} className="mr-1" aria-hidden />
                  Verified
                </span>
              ) : null}
              {phase === "error" || (phase === "ready" && !verified) ? (
                <span className="pill pill-crimson">Not connected</span>
              ) : null}
              <button
                type="button"
                className="btn btn-secondary h-[30px] px-3 text-[12px]"
                onClick={rerun}
                disabled={phase === "loading"}
              >
                <RefreshCw size={13} strokeWidth={2} aria-hidden />
                Run proof again
              </button>
            </div>
          </div>

          <div className="px-4 py-2">
            {phase === "ready" && proof ? (
              <div className="divide-y divide-line-subtle">
                {info ? <ProofRow label="App version" value={`${info.name} ${info.version}`} /> : null}
                {health ? <ProofRow label="IPC health" value={health} /> : null}
                <ProofRow label="Runtime" value={runtime ? "Tauri desktop" : "Browser preview"} />
                <ProofRow label="Database file" value={proof.dbPath} />
                <ProofRow label="Schema version" value={`v${proof.schemaVersion} (migration 0001_init applied)`} />
                <ProofRow label="World id" value={proof.worldId} />
                <ProofRow label="Save id" value={proof.saveId} />
                <ProofRow label="Save format version" value={`v${proof.saveFormatVersion}`} />
                <ProofRow label="Content version" value={proof.contentVersion} />
                <ProofRow
                  label="Save round-trip (write then read back)"
                  value={proof.saveRoundtripOk ? "Pass" : "Fail"}
                />
                <ProofRow label="Integrity check (structure + checksum)" value={proof.integrityOk ? "Pass" : "Fail"} />
                <ProofRow label="Saves stored" value={String(proof.saveCount)} />
              </div>
            ) : null}

            {phase === "loading" ? (
              <div className="space-y-2 py-2" aria-live="polite">
                <div className="h-4 w-2/3 rounded-[4px] bg-panel-raised" />
                <div className="h-4 w-1/2 rounded-[4px] bg-panel-raised" />
                <div className="h-4 w-3/5 rounded-[4px] bg-panel-raised" />
                <span className="sr-only">Running the SQLite proof</span>
              </div>
            ) : null}

            {phase === "error" && proofError ? (
              <div className="flex items-start gap-2.5 py-3" role="alert">
                <CircleAlert size={17} className="mt-0.5 shrink-0 text-crimson-bright" aria-hidden />
                <div>
                  <div className="text-[13px] font-semibold text-ink">Proof not run in this view</div>
                  <p className="mt-1 max-w-[720px] text-[12px] leading-[18px] text-ink-2">{proofError}</p>
                  <p className="mt-1.5 text-[11.5px] leading-[16px] text-ink-3">
                    In the browser preview there is no Tauri bridge, so this is expected. The same
                    proof runs headless with{" "}
                    <code className="font-mono text-[11px] text-gold-bright">
                      cargo run -p me-app --bin me-simctl -- prove
                    </code>
                    .
                  </p>
                </div>
              </div>
            ) : null}
          </div>
        </section>

        <div className="grid grid-cols-1 gap-[10px] 2xl:grid-cols-2">
          {/* Token swatches */}
          <section className="panel" aria-label="Design tokens">
            <div className="flex items-center gap-2 border-b border-line-subtle px-4 py-3">
              <Palette size={16} strokeWidth={1.75} className="text-gold" aria-hidden />
              <h2 className="text-[15px] font-bold text-gold">Design Tokens</h2>
              <span className="ml-auto text-[11px] text-ink-3">from the reference image</span>
            </div>
            <div className="space-y-3.5 px-4 py-3.5">
              {SWATCH_GROUPS.map((group) => (
                <div key={group.title}>
                  <div className="label-caps mb-2">{group.title}</div>
                  <div className="grid grid-cols-2 gap-x-4 gap-y-1.5 sm:grid-cols-3">
                    {group.swatches.map(({ name, hex }) => (
                      <div key={name} className="flex items-center gap-2">
                        <span
                          className="h-5 w-5 shrink-0 rounded-[4px] border border-line-strong"
                          style={{ backgroundColor: `var(${name})` }}
                          aria-hidden
                        />
                        <span className="min-w-0 leading-tight">
                          <span className="block truncate font-mono text-[10.5px] text-ink-2">{name}</span>
                          <span className="block font-mono text-[10.5px] text-ink-3">{hex}</span>
                        </span>
                      </div>
                    ))}
                  </div>
                </div>
              ))}
            </div>
          </section>

          {/* Type and components */}
          <div className="flex flex-col gap-[10px]">
            <section className="panel" aria-label="Type scale">
              <div className="flex items-center gap-2 border-b border-line-subtle px-4 py-3">
                <Type size={16} strokeWidth={1.75} className="text-gold" aria-hidden />
                <h2 className="text-[15px] font-bold text-gold">Type Scale</h2>
                <span className="ml-auto text-[11px] text-ink-3">specimens</span>
              </div>
              <div className="space-y-2.5 px-4 py-3.5">
                <div className="flex items-baseline justify-between gap-4 border-b border-line-subtle pb-2">
                  <span className="font-brand text-[20px] font-bold leading-[24px] tracking-[0.02em] text-ink">THE MAFIA EMPIRE</span>
                  <span className="font-mono text-[10.5px] text-ink-3">brand · Cinzel 700 · 20/24</span>
                </div>
                <div className="flex items-baseline justify-between gap-4 border-b border-line-subtle pb-2">
                  <span className="font-display text-[28px] font-bold leading-[32px] text-ink">Vesper Bay</span>
                  <span className="font-mono text-[10.5px] text-ink-3">display · Cormorant 700 · 28/32</span>
                </div>
                <div className="flex items-baseline justify-between gap-4 border-b border-line-subtle pb-2">
                  <span className="text-[15px] font-bold text-gold">Active Events</span>
                  <span className="font-mono text-[10.5px] text-ink-3">section · Inter 700 · 15/20 · gold</span>
                </div>
                <div className="flex items-baseline justify-between gap-4 border-b border-line-subtle pb-2">
                  <span className="label-caps">Quick Actions</span>
                  <span className="font-mono text-[10.5px] text-ink-3">label · Inter 600 · 11/14 · caps</span>
                </div>
                <div className="flex items-baseline justify-between gap-4 border-b border-line-subtle pb-2">
                  <span className="text-[13px] text-ink-2">You collected $125,430 from your businesses.</span>
                  <span className="font-mono text-[10.5px] text-ink-3">body · Inter 400 · 13/19</span>
                </div>
                <div className="flex items-baseline justify-between gap-4">
                  <span className="tabular text-[18px] font-bold text-cash">$2,487,650.00</span>
                  <span className="font-mono text-[10.5px] text-ink-3">value-lg · Inter 700 · 18/22 · tabular</span>
                </div>
              </div>
            </section>

            <section className="panel" aria-label="Component specimens">
              <div className="flex items-center gap-2 border-b border-line-subtle px-4 py-3">
                <h2 className="text-[15px] font-bold text-gold">Component Specimens</h2>
                <span className="ml-auto text-[11px] text-ink-3">not game state</span>
              </div>
              <div className="space-y-3.5 px-4 py-3.5">
                <div className="flex flex-wrap items-center gap-2">
                  <button type="button" className="btn btn-primary">Primary Action</button>
                  <button type="button" className="btn btn-secondary">Secondary</button>
                  <button type="button" className="btn btn-ghost">Ghost</button>
                  <button type="button" className="btn btn-danger">Danger</button>
                  <button type="button" className="btn btn-gold">Gold · Progression</button>
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  <span className="pill pill-active">Active</span>
                  <span className="pill pill-gold">Pending</span>
                  <span className="pill pill-crimson">At War</span>
                  <span className="pill pill-neutral">Neutral</span>
                  <span className="ml-1 text-[11px] text-ink-3">Status pills, 20 px, fully round</span>
                </div>
                <div>
                  <div className="mb-1.5 flex items-center justify-between">
                    <span className="text-[11px] font-semibold text-ink-2">Territory Control</span>
                    <span className="tabular text-[11px] text-ink-3">specimen · 42%</span>
                  </div>
                  <div className="progress" role="progressbar" aria-label="Progress specimen" aria-valuemin={0} aria-valuemax={100} aria-valuenow={42}>
                    <span style={{ width: "42%" }} />
                  </div>
                </div>
                <p className="text-[11px] leading-[15px] text-ink-3">
                  Panels are rectangles with a 6 px radius, a 1 px #26262B border and a 1 px top
                  highlight. Only pills, progress bars and avatars are round.
                </p>
              </div>
            </section>
          </div>
        </div>
      </div>
      </main>
  );

  if (framed) {
    return (
      <div className="flex h-full min-h-0 flex-col overflow-hidden bg-void text-ink">
        <DashboardTopNav view={view} activeTab="more" onNotice={() => undefined} />
        <ResourceStrip view={view} />
        {diagnostics}
      </div>
    );
  }

  return (
    <div className="flex h-full min-h-0 flex-col overflow-hidden bg-void text-ink">{diagnostics}</div>
  );
}
