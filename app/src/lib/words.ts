const DAY = 86_400_000;
const date = (d: string) => new Date(`${d}T00:00:00Z`).getTime();
const part = (ms: number, o: Intl.DateTimeFormatOptions, zone?: string) => new Intl.DateTimeFormat('en-GB', { ...o, timeZone: zone }).format(ms);

/** Today as `YYYY-MM-DD` in the time zone of the device. */
export function localDay(d = new Date()) {
	const two = (n: number) => String(n).padStart(2, '0');
	return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
}

export function dueWords(due: string, today: string) {
	const days = Math.round((date(due) - date(today)) / DAY);
	if (days === 0) return 'Today';
	if (days === 1) return 'Tomorrow';
	if (days === -1) return 'Yesterday';
	if (days < 0 && days > -31) return `${-days} days late`;
	if (days > 0 && days < 7) return part(date(due), { weekday: 'long' }, 'UTC');
	return part(date(due), { day: 'numeric', month: 'short', year: due.slice(0, 4) === today.slice(0, 4) ? undefined : 'numeric' }, 'UTC');
}

export function ago(ms: number, now = Date.now()) {
	const min = Math.floor((now - ms) / 60_000);
	if (min < 1) return 'just now';
	if (min < 60) return `${min} min ago`;
	const [then, today] = [localDay(new Date(ms)), localDay(new Date(now))];
	if (then === today) return `${Math.floor(min / 60)} h ago`;
	if (date(today) - date(then) === DAY) return 'yesterday';
	return part(ms, { day: 'numeric', month: 'short', year: then.slice(0, 4) === today.slice(0, 4) ? undefined : 'numeric' });
}

export function answerLine(a: { found: 'match' | 'wholelabel' | 'nothing'; label: string | null; when: string | null; count: number }) {
	if (a.found === 'nothing') return 'No notes fit this question';
	if (a.found === 'wholelabel') return `Nothing in ${a.label} fits ${a.when ?? 'these words'}, so here is everything in ${a.label}`;
	return `${a.count} ${a.count === 1 ? 'note' : 'notes'}${a.label ? ` in ${a.label}` : ''}${a.when ? ` for ${a.when}` : ''}`;
}

type Look = { week: { flowers: number; wrote: boolean }[]; streak: number; total: number; open: number; today: string; hour: number };

/** What the teacher says: always about what really happened, and another line on another day. */
export function cheer({ week, streak, total, open, today, hour }: Look): { mood: 'happy' | 'proud' | 'sleepy'; text: string } {
	const now = week.at(-1);
	const pick = (...lines: string[]) => lines[Number(today.slice(-2)) % lines.length];
	const tasks = `${open} ${open === 1 ? 'task is' : 'tasks are'} open`;
	if (now?.flowers) {
		return { mood: 'proud', text: now.flowers === 1 ? pick('One done today. Look, it bloomed', 'That one is off your mind now', 'A flower for you. You earned it') : pick(`${now.flowers} done today. What a bouquet`, `${now.flowers} flowers today. Show-off`, `${now.flowers} finished, and the day is not even over`) };
	}
	if (hour >= 23 || hour < 5) return { mood: 'sleepy', text: pick('It is late. One line, then sleep', 'Write it down and let it go until morning', 'Plants sleep at night too, you know') };
	if (!streak && !total) return { mood: 'happy', text: 'Hi. Write something down, and your garden starts to grow' };
	if (!now?.wrote && streak > 1) return { mood: 'happy', text: pick(`${streak} days in a row. One line today keeps it going`, `Day ${streak + 1} is waiting for a line from you`) };
	if (!now?.wrote) return { mood: 'happy', text: pick('The soil is ready. What is on your mind?', 'Start small. One line counts', 'Good to see you. What did you learn?') };
	if (open) return { mood: 'happy', text: pick(`${tasks}. Start with the smallest`, `${tasks}. Finish one and it blooms`, `${tasks}. Which one takes five minutes?`) };
	return { mood: 'happy', text: streak > 1 ? pick(`${streak} days in a row. It shows`, `Day ${streak}. This is a habit now`) : pick('Nice, something is growing', 'That is today’s sprout') };
}
