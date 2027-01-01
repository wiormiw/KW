import { errors, words } from './id';

export type Lang = 'en' | 'id';
/** English until `startLang`, also in the tests. */
let now = $state<Lang>('en');

export const lang = () => now;
export const locale = () => (now === 'id' ? 'id-ID' : 'en-GB');

export function setLang(l: Lang) {
	now = l;
	localStorage.setItem('lang', l);
	document.documentElement.lang = l;
}

/** The choice of the user, or the language of the device. Not in the notes: each device has its own, like the theme. */
export function startLang() {
	now = (localStorage.getItem('lang') ?? navigator.language).startsWith('id') ? 'id' : 'en';
	document.documentElement.lang = now;
}

/** The English sentence is its own key. One without a translation stays English. */
export function t(text: string, values: Record<string, string | number> = {}) {
	const line = (now === 'id' && words[text]) || text;
	return line.replace(/\{(\w+)\}/g, (all, k) => (k in values ? String(values[k]) : all));
}

const HOLE = /\{\w*\}/;
const patterns = Object.entries(errors).map(([en, id]) => ({ id, find: new RegExp(`^${en.split(HOLE).map((s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('(.*)')}$`, 's') }));

/** An error from Rust, which only speaks English. Its `{}` are filled in order. */
export function told(e: unknown): string {
	const text = String(e);
	if (now === 'en') return text;
	for (const { id, find } of patterns) {
		const found = text.match(find);
		// A message can have another one inside.
		if (found) return id.split(HOLE).reduce((a, b, i) => a + told(found[i]) + b);
	}
	return text;
}
