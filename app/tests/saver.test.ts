import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { Saver, type Fields } from '../src/lib/saver';

const empty: Fields = { title: '', body: '', rich: '', label_id: '', due: '', done: false, pinned: false };
type Call = [string, string | null, object];

function make(id: string | null = 'n1', start: Fields = empty) {
	const calls: Call[] = [];
	const gates: (() => void)[] = [];
	let slow = false;
	let fail = false;
	const backend = {
		async create(f: Fields) {
			calls.push(['create', null, { ...f }]);
			if (slow) await new Promise<void>((r) => gates.push(r));
			if (fail) throw 'disk full';
			return 'new-id';
		},
		async patch(id: string, p: object) {
			calls.push(['patch', id, p]);
			if (slow) await new Promise<void>((r) => gates.push(r));
			if (fail) throw 'disk full';
		}
	};
	const states: string[] = [];
	const s = new Saver(backend, id, start, (x) => states.push(x));
	return { s, calls, gates, states, set slow(v: boolean) { slow = v; }, set fail(v: boolean) { fail = v; } };
}

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

test('typing saves once, after a pause, with only the changed field and the text it started from', async () => {
	const t = make('n1', { ...empty, body: 'old' });
	t.s.change({ body: 'a' });
	t.s.change({ body: 'ab' });
	expect(t.calls).toEqual([]);
	await vi.runAllTimersAsync();
	expect(t.calls).toEqual([['patch', 'n1', { body: 'ab', rich: '', seen_body: 'old', seen_rich: '' }]]);
});

test('a new note is created with the first real character, then patched', async () => {
	const t = make(null);
	t.s.change({ title: '  ' });
	await vi.runAllTimersAsync();
	expect(t.calls).toEqual([]);
	t.s.change({ title: 'x' });
	await vi.runAllTimersAsync();
	t.s.change({ title: 'xy' });
	await vi.runAllTimersAsync();
	expect(t.calls.map((c) => [c[0], c[1]])).toEqual([['create', null], ['patch', 'new-id']]);
});

test('a tick or a pin on a new note is not lost, because create does not know them', async () => {
	const t = make(null);
	t.s.change({ title: 'x', pinned: true });
	await t.s.flush();
	expect(t.calls.map((c) => c[0])).toEqual(['create', 'patch']);
	expect(t.calls[1][2]).toEqual({ pinned: true });
});

test('two saves never run at the same time, and text typed during a save is saved after it', async () => {
	const t = make(null);
	t.slow = true;
	t.s.change({ title: 'a' });
	const done = t.s.flush();
	await vi.advanceTimersByTimeAsync(0);
	t.s.change({ title: 'ab' });
	await vi.advanceTimersByTimeAsync(5000);
	expect(t.calls.length).toBe(1);
	t.slow = false;
	t.gates[0]();
	await done;
	await vi.runAllTimersAsync();
	expect(t.calls.map((c) => c[0])).toEqual(['create', 'patch']);
});

test('a failed save keeps the text, says so, and works again later', async () => {
	const t = make();
	t.fail = true;
	t.s.change({ body: 'precious' });
	await t.s.flush();
	expect(t.states.at(-1)).toBe('failed');
	expect(t.s.dirty).toBe(true);
	t.fail = false;
	await t.s.flush();
	expect(t.states.at(-1)).toBe('saved');
	expect(t.calls.at(-1)).toEqual(['patch', 'n1', { body: 'precious', rich: '', seen_body: '', seen_rich: '' }]);
});

test('a change from another device moves into a clean editor only', () => {
	const t = make('n1', { ...empty, body: 'old' });
	expect(t.s.refresh({ ...empty, body: 'from phone' })).toBe(true);
	expect(t.s.fields.body).toBe('from phone');
	t.s.change({ body: 'mine' });
	expect(t.s.refresh({ ...empty, body: 'phone again' })).toBe(false);
	expect(t.s.fields.body).toBe('mine');
});

test('typing something and taking it back saves nothing', async () => {
	const t = make('n1', { ...empty, body: 'a' });
	t.s.change({ body: 'ab' });
	t.s.change({ body: 'a' });
	await vi.runAllTimersAsync();
	expect(t.calls).toEqual([]);
});

test('the text and its format are always saved together', async () => {
	const t = make('n1', { ...empty, body: 'milk' });
	t.s.change({ body: '', rich: '{1}' });
	await t.s.flush();
	t.s.change({ rich: '{2}' });
	await t.s.flush();
	expect(t.calls.map((c) => c[2])).toEqual([
		{ body: '', rich: '{1}', seen_body: 'milk', seen_rich: '' },
		{ body: '', rich: '{2}', seen_body: '', seen_rich: '{1}' }
	]);
	expect(t.s.blank).toBe(false);
});
