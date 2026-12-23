import { CircleAlert, Crown, Minus, Plus } from "lucide-react";
import { useMemo, useState } from "react";

import type { CreateWorldRequest, CreationOptions } from "../../lib/ipc";

export interface CreateWorldPageProps {
  creation: CreationOptions;
  busy: boolean;
  error: string | null;
  onCreate: (request: CreateWorldRequest) => void;
}

function presetToMap(preset: { attribute: string; value: number }[]): Record<string, number> {
  const map: Record<string, number> = {};
  for (const entry of preset) {
    map[entry.attribute] = entry.value;
  }
  return map;
}

/** Character creation: name, portrait, background and the attribute point budget. */
export function CreateWorldPage({ creation, busy, error, onCreate }: CreateWorldPageProps) {
  const [playerName, setPlayerName] = useState("");
  const [characterName, setCharacterName] = useState("");
  const [backgroundId, setBackgroundId] = useState(creation.backgrounds[0]?.id ?? "");
  const [portraitId, setPortraitId] = useState(creation.portraits[0]?.id ?? "");
  const [values, setValues] = useState<Record<string, number>>(() =>
    presetToMap(creation.backgrounds[0]?.preset ?? []),
  );

  const background = creation.backgrounds.find((item) => item.id === backgroundId);
  const spent = useMemo(
    () => creation.attributes.reduce((sum, item) => sum + (values[item.id] ?? 0), 0),
    [creation.attributes, values],
  );
  const remaining = creation.attributeBudget - spent;
  const namesOk = playerName.trim().length >= 2 && characterName.trim().length >= 2;
  const budgetOk = remaining === 0;
  const canSubmit = namesOk && budgetOk && !busy;

  function chooseBackground(id: string) {
    setBackgroundId(id);
    const next = creation.backgrounds.find((item) => item.id === id);
    if (next) {
      setValues(presetToMap(next.preset));
    }
  }

  function adjust(id: string, delta: number) {
    const current = values[id] ?? creation.attributeMin;
    const nextValue = Math.min(creation.attributeMax, Math.max(creation.attributeMin, current + delta));
    if (delta > 0 && remaining <= 0) {
      return;
    }
    setValues((previous) => ({ ...previous, [id]: nextValue }));
  }

  function submit() {
    if (!canSubmit) {
      return;
    }
    onCreate({
      playerName: playerName.trim(),
      characterName: characterName.trim(),
      background: backgroundId,
      portraitId,
      attributes: creation.attributes.map((item) => ({
        attribute: item.id,
        value: values[item.id] ?? creation.attributeMin,
      })),
    });
  }

  return (
    <div className="flex min-h-0 flex-1 justify-center overflow-y-auto bg-void px-6 py-5">
      <div className="w-full max-w-[1000px]">
        <header className="flex items-start gap-4">
          <div className="flex h-[52px] w-[52px] shrink-0 items-center justify-center rounded-[6px] border border-gold-line bg-[rgba(210,165,72,0.10)]">
            <Crown size={28} strokeWidth={1.75} className="text-gold" aria-hidden />
          </div>
          <div>
            <div className="label-caps text-gold">New solo world · {creation.worldName}</div>
            <h1 className="mt-1 font-display text-[32px] font-bold leading-[36px] text-ink">Found your empire</h1>
            <p className="mt-1 max-w-[680px] text-[12.5px] leading-[18px] text-ink-2">
              Name your boss, pick a face and a past, and spend your {creation.attributeBudget}{" "}
              attribute points. The engine starts your crew, your fronts, rival crews and world events
              the moment you step in.
            </p>
          </div>
        </header>

        {error ? (
          <div
            className="mt-5 flex items-start gap-2.5 rounded-[6px] border border-crimson-bright/40 bg-[rgba(224,36,58,0.10)] px-3.5 py-3"
            role="alert"
          >
            <CircleAlert size={17} className="mt-0.5 shrink-0 text-crimson-bright" aria-hidden />
            <p className="text-[12.5px] leading-[18px] text-ink">{error}</p>
          </div>
        ) : null}

        <div className="mt-5 grid grid-cols-1 gap-[10px] lg:grid-cols-[minmax(0,1fr)_320px]">
          <div className="flex flex-col gap-[10px]">
            {/* Names */}
            <section className="panel p-4" aria-label="Names">
              <h2 className="mb-3 text-[15px] font-bold text-gold">Who are you?</h2>
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <label className="block">
                  <span className="label-caps mb-1.5 block">Your name (player)</span>
                  <input
                    type="text"
                    value={playerName}
                    maxLength={24}
                    onChange={(event) => setPlayerName(event.target.value)}
                    placeholder="e.g. Alex"
                    className="h-[36px] w-full rounded-[5px] border border-line-strong bg-inset px-3 text-[13px] text-ink placeholder:text-ink-3"
                  />
                </label>
                <label className="block">
                  <span className="label-caps mb-1.5 block">Character name</span>
                  <input
                    type="text"
                    value={characterName}
                    maxLength={24}
                    onChange={(event) => setCharacterName(event.target.value)}
                    placeholder="e.g. Vito Moretti"
                    className="h-[36px] w-full rounded-[5px] border border-line-strong bg-inset px-3 text-[13px] text-ink placeholder:text-ink-3"
                  />
                </label>
              </div>
              <p className="mt-2 text-[11px] text-ink-3">2 to 24 letters, digits, spaces, apostrophes or hyphens.</p>
            </section>

            {/* Background */}
            <section className="panel p-4" aria-label="Background">
              <h2 className="mb-2.5 text-[15px] font-bold text-gold">Background</h2>
              <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 xl:grid-cols-3" role="radiogroup" aria-label="Background">
                {creation.backgrounds.map((item) => {
                  const selected = item.id === backgroundId;
                  return (
                    <button
                      key={item.id}
                      type="button"
                      role="radio"
                      aria-checked={selected}
                      onClick={() => chooseBackground(item.id)}
                      className={`rounded-[5px] border px-3 py-2.5 text-left transition-colors duration-[110ms] ${
                        selected
                          ? "border-gold-line bg-[rgba(210,165,72,0.10)]"
                          : "border-line bg-panel-raised hover:bg-hover"
                      }`}
                    >
                      <div className={`text-[13px] font-semibold ${selected ? "text-gold-bright" : "text-ink"}`}>
                        {item.label}
                      </div>
                      <div className="mt-0.5 text-[11px] leading-[15px] text-ink-2">{item.description}</div>
                    </button>
                  );
                })}
              </div>
              {background ? (
                <p className="mt-2 text-[11px] text-ink-3">
                  Choosing a background loads its preset. You can adjust every attribute below.
                </p>
              ) : null}
            </section>

            {/* Attributes */}
            <section className="panel p-4" aria-label="Attributes">
              <div className="mb-2.5 flex flex-wrap items-center gap-2">
                <h2 className="text-[15px] font-bold text-gold">Attributes</h2>
                <span
                  className={`tabular ml-auto text-[12.5px] font-semibold ${
                    remaining === 0 ? "text-cash" : remaining < 0 ? "text-crimson-text" : "text-gold-bright"
                  }`}
                  role="status"
                  aria-live="polite"
                >
                  Spent {spent} / {creation.attributeBudget} ·{" "}
                  {remaining >= 0 ? `${remaining} left` : `${Math.abs(remaining)} over`}
                </span>
              </div>
              <div className="grid grid-cols-1 gap-x-5 gap-y-2 sm:grid-cols-2">
                {creation.attributes.map((attribute) => {
                  const value = values[attribute.id] ?? creation.attributeMin;
                  return (
                    <div key={attribute.id} className="flex items-center gap-2" title={attribute.description}>
                      <div className="min-w-0 flex-1">
                        <div className="text-[12.5px] font-medium leading-[16px] text-ink">{attribute.label}</div>
                        <div className="h-[3px] w-full max-w-[120px] overflow-hidden rounded-full bg-[#2a2a30]">
                          <span
                            className="block h-full rounded-full bg-gold"
                            style={{ width: `${Math.min(100, (value / 20) * 100)}%` }}
                          />
                        </div>
                      </div>
                      <button
                        type="button"
                        className="icon-btn h-[26px] w-[26px]"
                        aria-label={`Decrease ${attribute.label}`}
                        onClick={() => adjust(attribute.id, -1)}
                        disabled={value <= creation.attributeMin || busy}
                      >
                        <Minus size={13} strokeWidth={2} aria-hidden />
                      </button>
                      <span className="tabular w-[24px] text-center text-[13px] font-semibold text-ink">{value}</span>
                      <button
                        type="button"
                        className="icon-btn h-[26px] w-[26px]"
                        aria-label={`Increase ${attribute.label}`}
                        onClick={() => adjust(attribute.id, 1)}
                        disabled={value >= creation.attributeMax || remaining <= 0 || busy}
                      >
                        <Plus size={13} strokeWidth={2} aria-hidden />
                      </button>
                    </div>
                  );
                })}
              </div>
              <p className="mt-3 text-[11px] leading-[15px] text-ink-3">
                Each attribute stays between {creation.attributeMin} and {creation.attributeMax}. The
                budget must be spent exactly: {creation.attributeBudget} points in total.
              </p>
            </section>
          </div>

          {/* Portrait + start package */}
          <div className="flex flex-col gap-[10px]">
            <section className="panel p-4" aria-label="Portrait">
              <h2 className="mb-2.5 text-[15px] font-bold text-gold">Portrait</h2>
              <div className="grid grid-cols-2 gap-2" role="radiogroup" aria-label="Portrait">
                {creation.portraits.map((portrait) => {
                  const selected = portrait.id === portraitId;
                  return (
                    <button
                      key={portrait.id}
                      type="button"
                      role="radio"
                      aria-checked={selected}
                      onClick={() => setPortraitId(portrait.id)}
                      className={`overflow-hidden rounded-[5px] border text-left transition-colors duration-[110ms] ${
                        selected ? "border-gold bg-[rgba(210,165,72,0.10)]" : "border-line bg-panel-raised hover:bg-hover"
                      }`}
                    >
                      <img
                        src={`/assets/portrait-${portrait.id}.jpg`}
                        alt={portrait.label}
                        className="h-[150px] w-full object-cover object-top 2xl:h-[168px]"
                      />
                      <div
                        className={`px-2 py-1.5 text-[12px] font-semibold ${
                          selected ? "text-gold-bright" : "text-ink"
                        }`}
                      >
                        {portrait.label}
                      </div>
                    </button>
                  );
                })}
              </div>
            </section>

            <section className="panel-gold p-4" aria-label="Start package">
              <h2 className="text-[15px] font-bold text-gold-bright">Start package</h2>
              <ul className="mt-2 space-y-1.5 text-[12px] leading-[17px] text-ink-2">
                <li className="tabular">Stake: {creation.startingCashDisplay} from the mint, minus the Corner Bar purchase.</li>
                <li>Corner Bar under your name and a Chop Shop under your crew.</li>
                <li>Home district Lantern Quarter in {creation.cityName}.</li>
                <li>Rival AI crews, world events and a local save with backups.</li>
                <li className="tabular">{creation.startingTokens} Empire Tokens, earned by playing only.</li>
              </ul>
              <button
                type="button"
                className="btn btn-primary mt-3.5 h-[38px] w-full text-[13px] font-bold"
                disabled={!canSubmit}
                onClick={submit}
              >
                {busy ? "Founding your empire…" : "Found my empire"}
              </button>
              {!namesOk ? (
                <p className="mt-2 text-[11px] text-ink-3">Enter both names (2 or more characters).</p>
              ) : !budgetOk ? (
                <p className="mt-2 text-[11px] text-gold-bright">
                  Spend exactly {creation.attributeBudget} attribute points to continue.
                </p>
              ) : null}
            </section>
          </div>
        </div>
      </div>
    </div>
  );
}
