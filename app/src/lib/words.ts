import { locale, t } from './i18n.svelte';

const DAY = 86_400_000;
const date = (d: string) => new Date(`${d}T00:00:00Z`).getTime();
const part = (ms: number, o: Intl.DateTimeFormatOptions, zone?: string) => new Intl.DateTimeFormat(locale(), { ...o, timeZone: zone }).format(ms);

/** Today as `YYYY-MM-DD` in the time zone of the device. */
export function localDay(d = new Date()) {
	const two = (n: number) => String(n).padStart(2, '0');
	return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
}

export function dueWords(due: string, today: string) {
	const days = Math.round((date(due) - date(today)) / DAY);
	if (days === 0) return t('Today');
	if (days === 1) return t('Tomorrow');
	if (days === -1) return t('Yesterday');
	if (days < 0 && days > -31) return t('{n} days late', { n: -days });
	if (days > 0 && days < 7) return part(date(due), { weekday: 'long' }, 'UTC');
	return part(date(due), { day: 'numeric', month: 'short', year: due.slice(0, 4) === today.slice(0, 4) ? undefined : 'numeric' }, 'UTC');
}

export function ago(ms: number, now = Date.now()) {
	const min = Math.floor((now - ms) / 60_000);
	if (min < 1) return t('just now');
	if (min < 60) return t('{n} min ago', { n: min });
	const [then, today] = [localDay(new Date(ms)), localDay(new Date(now))];
	if (then === today) return t('{n} h ago', { n: Math.floor(min / 60) });
	if (date(today) - date(then) === DAY) return t('yesterday');
	return part(ms, { day: 'numeric', month: 'short', year: then.slice(0, 4) === today.slice(0, 4) ? undefined : 'numeric' });
}

export function answerLine(a: { found: 'match' | 'wholelabel' | 'nothing'; label: string | null; when: string | null; count: number }) {
	if (a.found === 'nothing') return t('No notes fit this question');
	const [from, to] = a.when?.split(' to ') ?? [];
	const when = to ? t('{from} to {to}', { from, to }) : a.when;
	if (a.found === 'wholelabel') return t('Nothing in {label} fits {when}, so here is everything in {label}', { label: a.label ?? '', when: when ?? t('these words') });
	return t(a.count === 1 ? '{n} note' : '{n} notes', { n: a.count }) + (a.label ? t(' in {label}', { label: a.label }) : '') + (when ? t(' for {when}', { when }) : '');
}

type Look = { week: { flowers: number; wrote: boolean }[]; streak: number; total: number; open: number; today: string; hour: number };

/** What the teacher says: always about what really happened, and another line on another day. */
export function cheer({ week, streak, total, open, today, hour }: Look): { mood: 'happy' | 'proud' | 'sleepy'; text: string } {
	const now = week.at(-1);
	const pick = (n: number, ...lines: string[]) => t(lines[Number(today.slice(-2)) % lines.length], { n });
	if (now?.flowers) {
		return { mood: 'proud', text: now.flowers === 1 ? pick(1, 'One done today. Look, it bloomed', 'That one is off your mind now', 'A flower for you. You earned it') : pick(now.flowers, '{n} done today. What a bouquet', '{n} flowers today. Show-off', '{n} finished, and the day is not even over') };
	}
	if (hour >= 23 || hour < 5) return { mood: 'sleepy', text: pick(0, 'It is late. One line, then sleep', 'Write it down and let it go until morning', 'Plants sleep at night too, you know') };
	if (!streak && !total) return { mood: 'happy', text: t('Hi. Write something down, and your garden starts to grow') };
	if (!now?.wrote && streak > 1) return { mood: 'happy', text: Number(today.slice(-2)) % 2 ? t('Day {n} is waiting for a line from you', { n: streak + 1 }) : t('{n} days in a row. One line today keeps it going', { n: streak }) };
	if (!now?.wrote) return { mood: 'happy', text: pick(0, 'The soil is ready. What is on your mind?', 'Start small. One line counts', 'Good to see you. What did you learn?') };
	if (open) return { mood: 'happy', text: open === 1
		? pick(1, '{n} task is open. Start with the smallest', '{n} task is open. Finish one and it blooms', '{n} task is open. Which one takes five minutes?')
		: pick(open, '{n} tasks are open. Start with the smallest', '{n} tasks are open. Finish one and it blooms', '{n} tasks are open. Which one takes five minutes?') };
	return { mood: 'happy', text: streak > 1 ? pick(streak, '{n} days in a row. It shows', 'Day {n}. This is a habit now') : pick(0, 'Nice, something is growing', 'That is today’s sprout') };
}
