/** Format integer cents as US dollars, for example `248765000` -> `$2,487,650.00`. */
export function formatMoney(cents: number, options: { showCents?: boolean } = {}): string {
  const { showCents = true } = options;
  if (!Number.isFinite(cents)) {
    return "—";
  }
  const whole = Math.trunc(cents);
  const sign = whole < 0 ? "-" : "";
  const abs = Math.abs(whole);
  const dollars = Math.floor(abs / 100);
  const rest = abs % 100;
  const grouped = dollars.toLocaleString("en-US");
  return showCents ? `${sign}$${grouped}.${String(rest).padStart(2, "0")}` : `${sign}$${grouped}`;
}

/** Local date and time in the reference style: `Dec 22, 2026, 7:14 PM`. */
export function formatClock(date: Date): string {
  return new Intl.DateTimeFormat("en-US", {
    month: "short",
    day: "numeric",
    year: "numeric",
    hour: "numeric",
    minute: "2-digit",
  }).format(date);
}

/** Compact relative time for list rows: `2m ago`, `3h ago`, `2d ago`. */
export function formatRelative(past: Date, now: Date = new Date()): string {
  const seconds = Math.max(0, Math.floor((now.getTime() - past.getTime()) / 1000));
  if (seconds < 60) {
    return "just now";
  }
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) {
    return `${minutes}m ago`;
  }
  const hours = Math.floor(minutes / 60);
  if (hours < 24) {
    return `${hours}h ago`;
  }
  const days = Math.floor(hours / 24);
  return `${days}d ago`;
}

/** XP label that matches the level progress bar: current XP toward the next level. */
export function formatLevelXp(xp: number, xpForNextLevel: number): string {
  if (xp >= xpForNextLevel) {
    return `${xp.toLocaleString("en-US")} XP · top level`;
  }
  return `${xp.toLocaleString("en-US")} / ${xpForNextLevel.toLocaleString("en-US")} XP`;
}
