import {
  Activity,
  ArrowRight,
  Briefcase,
  CalendarDays,
  Cloud,
  CloudFog,
  CloudRain,
  Crown,
  DollarSign,
  Gem,
  Globe,
  Map,
  Shield,
  Star,
  Store,
  Sun,
  Swords,
  Timer,
  Users,
  Wind,
  Zap,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";

const ICONS: Record<string, LucideIcon> = {
  star: Star,
  shield: Shield,
  dollar: DollarSign,
  crown: Crown,
  users: Users,
  gem: Gem,
  map: Map,
  briefcase: Briefcase,
  store: Store,
  globe: Globe,
  swords: Swords,
  zap: Zap,
  activity: Activity,
  calendar: CalendarDays,
  timer: Timer,
  arrow: ArrowRight,
};

const ACCENTS: Record<string, { text: string; tint: string }> = {
  gold: { text: "text-gold", tint: "bg-[rgba(210,165,72,0.12)]" },
  cash: { text: "text-cash", tint: "bg-[rgba(78,210,122,0.12)]" },
  green: { text: "text-cash", tint: "bg-[rgba(78,210,122,0.12)]" },
  crimson: { text: "text-crimson-bright", tint: "bg-[rgba(224,36,58,0.14)]" },
  cyan: { text: "text-cyan", tint: "bg-[rgba(69,198,232,0.12)]" },
  purple: { text: "text-rank", tint: "bg-[rgba(180,92,240,0.14)]" },
  police: { text: "text-police", tint: "bg-[rgba(91,127,166,0.16)]" },
  neutral: { text: "text-ink-2", tint: "bg-[rgba(255,255,255,0.05)]" },
};

const DEFAULT_ACCENT = ACCENTS.neutral as { text: string; tint: string };

/** Text and tint classes for an engine accent key. */
export function accentClass(accent: string): { text: string; tint: string } {
  return ACCENTS[accent] ?? DEFAULT_ACCENT;
}

const WEATHER_ICONS: Record<string, LucideIcon> = {
  clear: Sun,
  overcast: Cloud,
  rain: CloudRain,
  fog: CloudFog,
  wind: Wind,
};

/** Icon rendered from an engine icon key. */
export function Glyph({ name, size = 14, className }: { name: string; size?: number; className?: string }) {
  const Icon = ICONS[name] ?? Activity;
  return <Icon size={size} strokeWidth={2} className={className} aria-hidden />;
}

/** Weather icon rendered from an engine weather code. */
export function WeatherGlyph({ code, size = 14, className }: { code: string; size?: number; className?: string }) {
  const Icon = WEATHER_ICONS[code] ?? Cloud;
  return <Icon size={size} className={className} aria-hidden />;
}
