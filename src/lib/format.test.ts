import { describe, expect, it } from "vitest";

import { formatClock, formatMoney, formatRelative } from "./format";

describe("formatMoney", () => {
  it("formats cents as grouped dollars with two decimals", () => {
    expect(formatMoney(248_765_000)).toBe("$2,487,650.00");
    expect(formatMoney(5)).toBe("$0.05");
    expect(formatMoney(0)).toBe("$0.00");
  });

  it("handles negative amounts and the compact option", () => {
    expect(formatMoney(-1_250)).toBe("-$12.50");
    expect(formatMoney(248_765_000, { showCents: false })).toBe("$2,487,650");
  });

  it("returns an em dash for non-finite input", () => {
    expect(formatMoney(Number.NaN)).toBe("—");
  });
});

describe("formatClock", () => {
  it("formats a local date and time", () => {
    const text = formatClock(new Date(2026, 11, 22, 19, 14));
    expect(text).toContain("Dec");
    expect(text).toContain("2026");
    expect(text).toMatch(/7:14\s?PM/);
  });
});

describe("formatRelative", () => {
  const now = new Date(2026, 11, 22, 12, 0, 0);
  it("formats past times", () => {
    expect(formatRelative(new Date(2026, 11, 22, 11, 59, 30), now)).toBe("just now");
    expect(formatRelative(new Date(2026, 11, 22, 11, 58, 0), now)).toBe("2m ago");
    expect(formatRelative(new Date(2026, 11, 22, 9, 0, 0), now)).toBe("3h ago");
    expect(formatRelative(new Date(2026, 11, 20, 12, 0, 0), now)).toBe("2d ago");
  });
});
