import { readdirSync, readFileSync } from 'node:fs';
import { afterEach, expect, test, vi } from 'vitest';
import { setLang, t, told } from '../src/lib/i18n.svelte';
import { errors, words } from '../src/lib/id';
import { answerLine, cheer, dueWords } from '../src/lib/words';

const read = (dir: string, end: RegExp) => readdirSync(dir, { recursive: true, encoding: 'utf8' }).filter((f) => end.test(f)).map((f) => readFileSync(`${dir}/${f}`, 'utf8')).join('\n');
const holes = (s: string) => [...s.matchAll(/\{\w*\}/g)].map((m) => m[0]);

vi.stubGlobal('localStorage', { setItem() {} });
vi.stubGlobal('document', { documentElement: {} });
afterEach(() => setLang('en'));

test('each sentence on the screen has an Indonesian one', () => {
	const used = [...read('src', /\.(svelte|ts)$/).matchAll(/\bt\('((?:[^'\\]|\\.)*)'/g)].map((m) => m[1]);
	expect(used.length).toBeGreaterThan(150);
	expect([...new Set(used)].filter((k) => !(k in words))).toEqual([]);
});

test('a translation keeps the values', () => {
	for (const [en, id] of Object.entries(words)) expect([...new Set(holes(id))].sort(), en).toEqual([...new Set(holes(en))].sort());
	for (const [en, id] of Object.entries(errors)) expect(holes(id), en).toEqual(holes(en));
});

test('each translated error is still one that Rust says', () => {
	const rust = (read('../src/kw-core/src', /\.rs$/) + read('src-tauri/src', /\.rs$/)).replaceAll('\\"', '"');
	expect(Object.keys(errors).filter((k) => !rust.includes(k))).toEqual([]);
});

test('Indonesian on the screen', () => {
	setLang('id');
	expect(t('Delete {name}', { name: 'Resep $&' })).toBe('Hapus Resep $&');
	expect(t('not translated')).toBe('not translated');
	expect(dueWords('2027-01-05', '2027-01-01')).toBe('Selasa');
	expect(answerLine({ found: 'match', label: 'Task', when: '2027-01-04 to 2027-01-10', count: 2 })).toBe('2 catatan di Task untuk 2027-01-04 sampai 2027-01-10');
	expect(cheer({ week: [{ flowers: 0, wrote: true }], streak: 1, total: 0, open: 2, today: '2027-01-03', hour: 10 }).text).toBe('2 tugas belum selesai. Mulai dari yang terkecil');
	expect(told('Sheet "A", row 3 was skipped: This due date does not exist.')).toBe('Lembar "A", baris 3 dilewati: Tanggal tenggat ini tidak ada.');
	expect(told('something new')).toBe('something new');
});
