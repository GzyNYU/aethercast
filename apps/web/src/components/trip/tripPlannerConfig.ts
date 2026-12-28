import type React from 'react';
import { Bike, Camera, Car, Coffee, Compass, Tent } from 'lucide-react';

export type ActivityId =
  | 'city_walk'
  | 'running_cycling'
  | 'camping_hiking'
  | 'photography'
  | 'commute_drive'
  | 'outdoor_dining';

export type TimeWindowId = 'daytime' | 'morning' | 'afternoon' | 'evening' | 'all_24h';

export const ACTIVITIES: {
  id: ActivityId;
  zh: string;
  en: string;
  icon: React.FC<{ className?: string }>;
}[] = [
  { id: 'city_walk', zh: '城市漫步/逛岛', en: 'City Walk', icon: Compass },
  { id: 'running_cycling', zh: '跑步/骑行', en: 'Run & Cycle', icon: Bike },
  { id: 'camping_hiking', zh: '露营/徒步', en: 'Camp & Hike', icon: Tent },
  { id: 'photography', zh: '风光摄影', en: 'Photography', icon: Camera },
  { id: 'commute_drive', zh: '通勤/驾车', en: 'Commute', icon: Car },
  { id: 'outdoor_dining', zh: '户外休闲', en: 'Leisure & Park', icon: Coffee },
];

export const TIME_WINDOWS: { id: TimeWindowId; zh: string; en: string }[] = [
  { id: 'daytime', zh: '白天 08–22h', en: 'Daytime' },
  { id: 'morning', zh: '上午 07–12h', en: 'Morning' },
  { id: 'afternoon', zh: '下午 12–18h', en: 'Afternoon' },
  { id: 'evening', zh: '晚间 18–23h', en: 'Evening' },
  { id: 'all_24h', zh: '全天 24h', en: 'Full 24h' },
];

export function scorePalette(score: number) {
  if (score >= 80) {
    return {
      text: 'text-emerald-400',
      bar: 'bg-emerald-400',
      badge: 'bg-emerald-500/15 text-emerald-300 border-emerald-500/35',
      ring: 'border-emerald-400/50 bg-emerald-500/10',
    };
  }
  if (score >= 64) {
    return {
      text: 'text-sky-400',
      bar: 'bg-sky-400',
      badge: 'bg-sky-500/15 text-sky-300 border-sky-500/35',
      ring: 'border-sky-400/50 bg-sky-500/10',
    };
  }
  if (score >= 46) {
    return {
      text: 'text-amber-400',
      bar: 'bg-amber-400',
      badge: 'bg-amber-500/15 text-amber-300 border-amber-500/35',
      ring: 'border-amber-400/50 bg-amber-500/10',
    };
  }
  return {
    text: 'text-rose-400',
    bar: 'bg-rose-400',
    badge: 'bg-rose-500/15 text-rose-300 border-rose-500/35',
    ring: 'border-rose-400/50 bg-rose-500/10',
  };
}

export function formatDatePill(dateStr: string, idx: number, lang: 'zh' | 'en'): { tag: string; short: string } {
  const short = dateStr.length >= 10 ? dateStr.slice(5) : dateStr;
  if (idx === 0) return { tag: lang === 'zh' ? '今天' : 'Today', short };
  if (idx === 1) return { tag: lang === 'zh' ? '明天' : 'Tomorrow', short };
  if (idx === 2) return { tag: lang === 'zh' ? '后天' : '+2 Days', short };

  try {
    const dt = new Date(`${dateStr}T12:00:00Z`);
    const weekday = new Intl.DateTimeFormat(lang === 'zh' ? 'zh-CN' : 'en-US', {
      weekday: 'short',
      timeZone: 'UTC',
    }).format(dt);
    return { tag: weekday, short };
  } catch {
    return { tag: `+${idx}d`, short };
  }
}
