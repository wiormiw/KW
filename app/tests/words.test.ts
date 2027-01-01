import { expect, test } from 'vitest';
import { ago, answerLine, dueWords, localDay, cheer } from '../src/lib/words';

test('a due date is said the way people say it', () => {
	const t = '2027-01-01';
	expect(dueWords('2027-01-01', t)).toBe('Today');
	expect(dueWords('2027-01-02', t)).toBe('Tomorrow');
	expect(dueWords('2026-12-31', t)).toBe('Yesterday');
	expect(dueWords('2027-01-05', t)).toBe('Tuesday');
	expect(dueWords('2026-12-20', t)).toBe('12 days late');
	expect(dueWords('2027-03-31', t)).toBe('31 Mar');
	expect(dueWords('2028-03-31', t)).toBe('31 Mar 2028');
});

test('the day is the local one, not the one in London', () => {
	expect(localDay(new Date(2027, 0, 1, 0, 30))).toBe('2027-01-01');
	expect(localDay(new Date(2027, 11, 31, 23, 59))).toBe('2027-12-31');
});

test('the time since a change is short', () => {
	const now = new Date(2027, 0, 10, 12).getTime();
	expect(ago(now - 20_000, now)).toBe('just now');
	expect(ago(now - 5 * 60_000, now)).toBe('5 min ago');
	expect(ago(now - 3 * 3_600_000, now)).toBe('3 h ago');
	expect(ago(new Date(2027, 0, 9, 9).getTime(), now)).toBe('yesterday');
	expect(ago(new Date(2026, 5, 3).getTime(), now)).toBe('3 Jun 2026');
	expect(ago(now + 60_000, now)).toBe('just now');
});

test('the answer says what was found and what was not', () => {
	expect(answerLine({ found: 'match', label: 'Task', when: '2027', count: 2 })).toBe('2 notes in Task for 2027');
	expect(answerLine({ found: 'match', label: null, when: null, count: 1 })).toBe('1 note');
	expect(answerLine({ found: 'wholelabel', label: 'Task', when: '2031', count: 4 })).toBe('Nothing in Task fits 2031, so here is everything in Task');
	expect(answerLine({ found: 'wholelabel', label: 'Task', when: null, count: 4 })).toBe('Nothing in Task fits these words, so here is everything in Task');
	expect(answerLine({ found: 'nothing', label: 'Task', when: '2031', count: 0 })).toBe('No notes fit this question');
});

test('the teacher only praises what happened', () => {
	const day = (flowers = 0, wrote = flowers > 0) => ({ flowers, wrote });
	const look = (today: ReturnType<typeof day>, more = {}) => cheer({ week: [...Array(6).fill(day()), today], streak: 0, total: 0, open: 0, today: '2027-01-01', hour: 10, ...more });
	expect(look(day()).text).toContain('Write something');
	expect(look(day(1)).mood).toBe('proud');
	expect(look(day(3)).text).toMatch(/^3 /);
	expect(look(day(), { hour: 23 }).mood).toBe('sleepy');
	// A finished task late at night still gets its praise.
	expect(look(day(1), { hour: 23 }).mood).toBe('proud');
	for (const d of ['01', '02', '03']) {
		expect(look(day(), { streak: 4, today: `2027-01-${d}` }).text).toMatch(/[45]/);
		expect(look(day(0, true), { open: 1, streak: 1, today: `2027-01-${d}` }).text).toContain('1 task is open');
	}
});
