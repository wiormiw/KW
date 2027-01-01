/** What the text editor knows: its format, how it is saved, and how Markdown from an AI becomes a note. Loaded with the first open note. */
import '@fontsource-variable/arimo/wght.css';
import '@fontsource-variable/arimo/wght-italic.css';
import '@fontsource-variable/caveat/wght.css';
import '@fontsource-variable/eb-garamond/wght.css';
import '@fontsource-variable/eb-garamond/wght-italic.css';
import '@fontsource-variable/lora/wght.css';
import '@fontsource-variable/lora/wght-italic.css';
import '@fontsource-variable/merriweather/wght.css';
import '@fontsource-variable/merriweather/wght-italic.css';
import '@fontsource-variable/montserrat/wght.css';
import '@fontsource-variable/montserrat/wght-italic.css';
import '@fontsource-variable/playfair-display/wght.css';
import '@fontsource-variable/playfair-display/wght-italic.css';
import '@fontsource-variable/roboto/wght.css';
import '@fontsource-variable/roboto/wght-italic.css';
import '@fontsource-variable/roboto-mono/wght.css';
import '@fontsource-variable/roboto-mono/wght-italic.css';
import '@fontsource/comic-neue/400.css';
import '@fontsource/comic-neue/400-italic.css';
import '@fontsource/comic-neue/700.css';
import '@fontsource/cousine/400.css';
import '@fontsource/cousine/400-italic.css';
import '@fontsource/cousine/700.css';
import '@fontsource/pacifico/400.css';
import '@fontsource/tinos/400.css';
import '@fontsource/tinos/400-italic.css';
import '@fontsource/tinos/700.css';
import { Extension, getSchema, type Editor, type JSONContent } from '@tiptap/core';
import { TaskItem, TaskList } from '@tiptap/extension-list';
import Subscript from '@tiptap/extension-subscript';
import Superscript from '@tiptap/extension-superscript';
import { TextStyle } from '@tiptap/extension-text-style';
import { MarkdownManager } from '@tiptap/markdown';
import StarterKit from '@tiptap/starter-kit';

/** The name in the menu, and the font that is in the app. Arimo, Tinos, Cousine and Comic Neue stand in for fonts that are not free. */
export const FONTS: Record<string, string> = {
	Arial: '"Arimo Variable", Arial, sans-serif',
	Caveat: '"Caveat Variable", cursive',
	'Comic Sans MS': '"Comic Neue", "Comic Sans MS", cursive',
	'Courier New': 'Cousine, "Courier New", monospace',
	'EB Garamond': '"EB Garamond Variable", serif',
	Lora: '"Lora Variable", serif',
	Merriweather: '"Merriweather Variable", serif',
	Montserrat: '"Montserrat Variable", sans-serif',
	Pacifico: 'Pacifico, cursive',
	'Playfair Display': '"Playfair Display Variable", serif',
	Roboto: '"Roboto Variable", sans-serif',
	'Roboto Mono': '"Roboto Mono Variable", monospace',
	'Times New Roman': 'Tinos, "Times New Roman", serif'
};
/** Names, not values: each theme has its own shade, so colored text can be read in both. */
export const COLORS = ['red', 'orange', 'yellow', 'green', 'teal', 'blue', 'purple', 'pink', 'grey'];
export const ALIGN = ['left', 'center', 'right', 'justify'];
export const LINES = [1, 1.15, 1.5, 2];
export const NUMBERS = { decimal: '1. a. i.', paren: '1) a) i)', outline: '1. 1.1. 1.1.1.', upper: 'A. a. i.', roman: 'I. A. 1.', zero: '01. a. i.' };
export const BULLETS = { disc: '• ◦ ▪', diamond: '❖ ➢ ▪', arrow: '➔ ◆ •', star: '★ ◦ ▪' };
export const MAX_INDENT = 8;
const SIZE = { min: 6, max: 96 };
const DEFAULT_SIZE = [12, 20, 16, 14, 12];

const one = <T>(list: readonly T[], v: unknown) => (list.includes(v as T) ? (v as T) : null);
const points = (v: unknown) => (typeof v === 'number' && v >= SIZE.min && v <= SIZE.max ? v : null);
const named = (css: string, prefix: string) => one(COLORS, css.match(new RegExp(`^var\\(--${prefix}-(\\w+)\\)$`))?.[1]);

/**
 * `read` takes a value from pasted HTML and `css` writes it. Both only let known values through,
 * because a note can also come from a file or from another device.
 */
function attribute<T>(name: string, read: (el: HTMLElement) => T | null, css: (v: unknown) => string | null) {
	return {
		[name]: {
			default: null,
			parseHTML: read,
			renderHTML: (a: Record<string, unknown>) => { const style = a[name] === null ? null : css(a[name]); return style ? { style } : {}; }
		}
	};
}
const listKind = (name: string, kinds: object, start: boolean) => ({
	[name]: {
		default: null,
		parseHTML: (el: HTMLElement) => one(Object.keys(kinds), el.getAttribute(`data-${name}`)),
		renderHTML: (a: Record<string, unknown>) => ({
			[`data-${name}`]: one(Object.keys(kinds), a[name]),
			style: start && Number.isSafeInteger(a.start) && a.start !== 1 ? `counter-reset: n ${Number(a.start) - 1}` : null
		})
	}
});

/** The parts of Google Docs that the editor library does not have, with the same keys. */
export const Docs = Extension.create<{ link: () => void }>({
	name: 'docs',
	// Before the keys of the lists, which would let Tab leave the text.
	priority: 1000,
	addOptions: () => ({ link: () => {} }),
	addGlobalAttributes: () => [
		{
			types: ['textStyle'],
			attributes: {
				...attribute('font', (el) => { const f = el.style.fontFamily.replace(/["']/g, '').split(',')[0].trim().toLowerCase(); return Object.keys(FONTS).find((n) => f && (n.toLowerCase() === f || FONTS[n].replace(/"/g, '').toLowerCase().startsWith(f + ','))) ?? null; }, (v) => (Object.hasOwn(FONTS, String(v)) ? `font-family: ${FONTS[String(v)]}` : null)),
				...attribute('size', (el) => { const [, n, unit] = el.style.fontSize.match(/^([\d.]+)(pt|px)$/) ?? []; return points(Math.round(Number(n) * (unit === 'px' ? 0.75 : 1))); }, (v) => (points(v) ? `font-size: ${v}pt` : null)),
				...attribute('color', (el) => named(el.style.color, 't'), (v) => one(COLORS, v) && `color: var(--t-${v})`),
				...attribute('mark', (el) => named(el.style.backgroundColor, 'h'), (v) => one(COLORS, v) && `background-color: var(--h-${v})`)
			}
		},
		{
			types: ['paragraph', 'heading'],
			attributes: {
				...attribute('align', (el) => one(ALIGN.slice(1), el.style.textAlign), (v) => one(ALIGN, v) && `text-align: ${v}`),
				// Docs counts in lines of text, and a line is 1.2 times the size of the letters.
				...attribute('line', (el) => LINES.find((l) => Math.abs(l * 1.2 - parseFloat(el.style.lineHeight)) < 0.01) ?? null, (v) => (one(LINES, v) ? `line-height: ${(Number(v) * 1.2).toFixed(2)}` : null)),
				...attribute('indent', (el) => one([1, 2, 3, 4, 5, 6, 7, 8], Number(el.style.marginLeft.match(/^([\d.]+)em$/)?.[1]) / 2), (v) => (one([1, 2, 3, 4, 5, 6, 7, 8], v) ? `margin-left: ${Number(v) * 2}em` : null))
			}
		},
		{ types: ['orderedList'], attributes: listKind('numbers', NUMBERS, true) },
		{ types: ['bulletList'], attributes: listKind('bullets', BULLETS, false) }
	],
	addKeyboardShortcuts() {
		const e = this.editor;
		const align = (a: string) => () => block(e, { align: a });
		return {
			Tab: () => (inList(e) ? (indent(e, 1), true) : e.commands.insertContent('\t')),
			'Shift-Tab': () => (inList(e) || indentOf(e) ? (indent(e, -1), true) : false),
			'Mod-]': () => indent(e, 1),
			'Mod-[': () => indent(e, -1),
			'Mod-Shift-l': align('left'),
			'Mod-Shift-e': align('center'),
			'Mod-Shift-r': align('right'),
			'Mod-Shift-j': align('justify'),
			'Alt-Shift-5': () => e.commands.toggleStrike(),
			'Mod-Shift-.': () => style(e, { size: sizeOf(e) + 1 }),
			'Mod-Shift-,': () => style(e, { size: sizeOf(e) - 1 }),
			'Mod-\\': () => clear(e),
			'Mod-k': () => (this.options.link(), true)
		};
	}
});

const inList = (e: Editor) => e.isActive('listItem') || e.isActive('taskItem');
const indentOf = (e: Editor) => Number(e.getAttributes(e.isActive('heading') ? 'heading' : 'paragraph').indent ?? 0);

/** For the selected letters, or for the next ones that are typed. */
export function style(e: Editor, attrs: Record<string, unknown>) {
	if (typeof attrs.size === 'number') attrs.size = Math.min(SIZE.max, Math.max(SIZE.min, Math.round(attrs.size)));
	return e.chain().focus().setMark('textStyle', attrs).removeEmptyTextStyle().run();
}
export const block = (e: Editor, attrs: Record<string, unknown>) => {
	if (attrs.align === 'left') attrs = { ...attrs, align: null };
	return e.chain().focus().updateAttributes('paragraph', attrs).updateAttributes('heading', attrs).run();
};
export function indent(e: Editor, by: 1 | -1) {
	for (const item of ['taskItem', 'listItem']) {
		if (e.isActive(item)) return by > 0 ? e.chain().focus().sinkListItem(item).run() : e.chain().focus().liftListItem(item).run();
	}
	return block(e, { indent: Math.min(MAX_INDENT, Math.max(0, indentOf(e) + by)) || null });
}
export const clear = (e: Editor) => e.chain().focus().unsetAllMarks().updateAttributes('paragraph', { align: null, line: null, indent: null }).updateAttributes('heading', { align: null, line: null, indent: null }).run();
export const sizeOf = (e: Editor): number => e.getAttributes('textStyle').size ?? DEFAULT_SIZE[e.getAttributes('heading').level ?? 0];

/** Starts a list, or gives the outermost list around the cursor another look. Nested lists follow it. */
export function listLook(e: Editor, type: 'orderedList' | 'bulletList', look: string) {
	if (!e.isActive(type)) e.chain().focus()[type === 'orderedList' ? 'toggleOrderedList' : 'toggleBulletList']().run();
	return e.chain().focus().command(({ tr, state }) => {
		const { $from } = state.selection;
		for (let d = 1; d <= $from.depth; d++) {
			if ($from.node(d).type.name !== type) continue;
			tr.setNodeAttribute($from.before(d), type === 'orderedList' ? 'numbers' : 'bullets', look === 'decimal' || look === 'disc' ? null : look);
			return true;
		}
		return false;
	}).run();
}

/** Only addresses that a browser or a mail program opens. Without a scheme, it is a web address. */
export function webAddress(text: string): string | null {
	const t = text.trim();
	if (!t || /\s/.test(t)) return null;
	const full = /^[a-z][a-z\d+.-]*:(?!\d)/i.test(t) ? t : /^[^/@]+@[^/@]+\.[^/@]+$/.test(t) ? `mailto:${t}` : `https://${t}`;
	try {
		return ['http:', 'https:', 'mailto:', 'tel:'].includes(new URL(full).protocol) ? full : null;
	} catch {
		return null;
	}
}

export const extensions = (link = () => {}) => [
	StarterKit.configure({
		heading: { levels: [1, 2, 3, 4] },
		// It adds an empty line to the end of a note that somebody only looks at.
		trailingNode: false,
		link: { openOnClick: false, defaultProtocol: 'https', protocols: ['mailto', 'tel'], isAllowedUri: (url) => webAddress(url ?? '') !== null }
	}),
	TextStyle,
	Subscript,
	Superscript,
	TaskList,
	TaskItem.configure({ nested: true }),
	Docs.configure({ link })
];

// ---- how a text is saved

export type Saved = { body: string; rich: string };

const paragraph = (text: string): JSONContent => (text ? { type: 'paragraph', content: [{ type: 'text', text }] } : { type: 'paragraph' });

/** `text` is shown if this version of KW cannot read the format. */
export function toDoc({ body, rich }: Saved, text = body): JSONContent {
	if (rich) {
		try {
			const doc = JSON.parse(rich);
			getSchema(extensions()).nodeFromJSON(doc).check();
			return doc;
		} catch {
			body = text;
		}
	}
	return { type: 'doc', content: body.split('\n').map(paragraph) };
}

/** Default values are left out, so the same text always gives the same letters. */
function tidy(n: JSONContent): JSONContent {
	const attrs = Object.entries(n.attrs ?? {}).filter(([, v]) => v !== null);
	return {
		type: n.type,
		...(attrs.length && { attrs: Object.fromEntries(attrs) }),
		...(n.marks?.length && { marks: n.marks.map((m) => tidy(m as JSONContent)) }),
		...(n.text !== undefined && { text: n.text }),
		...(n.content?.length && { content: n.content.map(tidy) })
	} as JSONContent;
}
const has = (n: JSONContent): boolean => !!n.text?.trim() || n.type === 'horizontalRule' || !!n.content?.some(has);

/** A text without any format stays plain text, as in the notes from before KW had formats. */
export function toSaved(doc: JSONContent): Saved {
	const d = tidy(doc);
	const lines = d.content ?? [];
	if (lines.every((p) => p.type === 'paragraph' && !p.attrs && (p.content ?? []).every((t) => t.type === 'text' && !t.marks))) {
		return { body: lines.map((p) => (p.content ?? []).map((t) => t.text).join('')).join('\n'), rich: '' };
	}
	return { body: '', rich: has(d) ? JSON.stringify(d) : '' };
}

// ---- a note that an AI wrote

export type Draft = Saved & { title: string; label_id: string; due: string };

const realDay = (d: string) => /^(19|[2-9]\d)\d\d-\d\d-\d\d$/.test(d) && new Date(`${d}T00:00:00Z`).toJSON()?.slice(0, 10) === d;

/** Reads the answer of an AI: a few lines like "Title: ...", then Markdown. Models forget rules, so each part can be missing. */
export function toDraft(answer: string, labels: { id: string; name: string }[]): Draft {
	let text = answer.replace(/<think>[\s\S]*?<\/think>/g, '').trim();
	text = text.replace(/^```(?:markdown|md)?\n([\s\S]*?)\n```$/, '$1').trim();
	const head: Record<string, string> = {};
	for (let m; (m = text.match(/^[*_]*(title|label|due)[*_]*:[*_]*[ \t]*(.*?)[*_]*[ \t]*(?:\n|$)/i)); text = text.slice(m[0].length).replace(/^\n+/, '')) head[m[1].toLowerCase()] ??= m[2].trim();
	text = text.replace(/^---\n+/, '');
	const first = text.match(/^#{1,6}[ \t]+(.+?)[ \t#]*(?:\n+|$)/);
	// The title has its own field, so it must not come again as the first heading.
	if (first && (!head.title || first[1].toLowerCase() === head.title.toLowerCase())) {
		head.title = first[1].replace(/[*_`]/g, '');
		text = text.slice(first[0].length);
	}
	// shortcut: notes have no tables or pictures, so a row becomes a list item and a picture becomes a link. Change it when the editor gets tables.
	const simple = text
		.replace(/^[ \t]*\|?[ \t:|-]*--[ \t:|-]*\|[ \t:|-]*(?:\n|$)/gm, '')
		.replace(/^[ \t]*\|(.+)\|[ \t]*$/gm, (_, row: string) => `- ${row.split('|').map((c) => c.trim()).join(', ')}`)
		.replace(/!\[([^\]]*)\]\(/g, '[$1](');
	let saved: Saved;
	try {
		const schema = getSchema(extensions());
		const doc = schema.nodeFromJSON(new MarkdownManager({ extensions: extensions() }).parse(simple));
		doc.check();
		saved = toSaved(doc.toJSON());
	} catch {
		saved = { body: text, rich: '' };
	}
	return {
		...saved,
		title: (head.title ?? '').slice(0, 500),
		label_id: labels.find((l) => l.name.toLowerCase() === head.label?.toLowerCase())?.id ?? '',
		due: realDay(head.due ?? '') ? head.due : ''
	};
}
