import { expect, test } from 'vitest';
import { getSchema } from '@tiptap/core';
import { extensions, firstCursor, picture, toDoc, toDraft, toSaved, webAddress } from '../src/lib/rich';

const p = (...content: object[]) => ({ type: 'paragraph', content });
const t = (text: string, ...marks: object[]) => (marks.length ? { type: 'text', text, marks } : { type: 'text', text });
const doc = (...content: object[]) => ({ type: 'doc', content });

test('a text without format stays the same plain text', () => {
	for (const body of ['', 'one', 'a\n\nb\n', '- not a list\n\ttab  two spaces ', '{"type":"doc"}']) {
		expect(toSaved(toDoc({ body, rich: '' }))).toEqual({ body, rich: '' });
	}
});

test('a format makes a document without the default values', () => {
	const s = toSaved(doc({ ...p(t('x', { type: 'bold' })), attrs: { align: null, line: null } }));
	expect(s.body).toBe('');
	expect(JSON.parse(s.rich)).toEqual(doc(p(t('x', { type: 'bold' }))));
	expect(toSaved(toDoc(s))).toEqual(s);
	expect(toSaved(doc({ type: 'paragraph', attrs: { align: 'center' }, content: [t('x')] })).rich).not.toBe('');
});

test('only a format without any text is an empty note', () => {
	const item = { type: 'bulletList', content: [{ type: 'listItem', content: [{ type: 'paragraph' }] }] };
	expect(toSaved(doc(item))).toEqual({ body: '', rich: '' });
});

test('a format that this version cannot read shows the text and not an empty note', () => {
	for (const rich of ['{', JSON.stringify(doc({ type: 'hologram' })), JSON.stringify(doc(t('loose')))]) {
		expect(toSaved(toDoc({ body: '', rich }, 'precious')).body).toBe('precious');
	}
});

test('links open web pages and mail, and nothing else', () => {
	expect(webAddress('example.com/a')).toBe('https://example.com/a');
	expect(webAddress('localhost:8080')).toBe('https://localhost:8080');
	expect(webAddress('me@example.com')).toBe('mailto:me@example.com');
	expect(webAddress('http://a.b')).toBe('http://a.b');
	for (const bad of ['', 'two words', 'javascript:alert(1)', 'file:///etc/passwd', 'data:text/html,x', ' JaVaScript:x']) expect(webAddress(bad), bad).toBeNull();
});

const labels = [{ id: 'g', name: 'Goals' }, { id: 'k', name: 'Knowledge' }];
const types = (rich: string) => JSON.parse(rich).content.map((n: { type: string }) => n.type);

test('an answer of an AI becomes a note with a title, label, date and real lists', () => {
	const d = toDraft('Title: One million\nLabel: goals\nDue: 2027-12-31\n\n## Plan\n\n1. **Save** more\n2. Earn more\n   - a raise\n\n- [ ] Open an account\n- [x] Decide\n', labels);
	expect(d).toMatchObject({ title: 'One million', label_id: 'g', due: '2027-12-31', body: '' });
	expect(types(d.rich)).toEqual(['heading', 'orderedList', 'taskList']);
	expect(d.rich).toContain('"checked":true');
	expect(d.rich).toContain('{"type":"bold"}');
});

test('an answer that breaks the rules still becomes a note', () => {
	const fenced = toDraft('<think>hm\n</think>\n```markdown\n# Omelette\n\nBeat **3** eggs.\n```', labels);
	expect(fenced).toMatchObject({ title: 'Omelette', label_id: '', due: '' });
	expect(fenced.rich).toContain('Beat ');
	expect(fenced.rich).not.toContain('Omelette');
	expect(toDraft('**Title:** A\n**Label:** none\n**Due:** 2027-02-30\n\n# A\n\nplain', labels)).toEqual({ title: 'A', label_id: '', due: '', body: 'plain', rich: '' });
	expect(toDraft('just words', labels)).toMatchObject({ title: '', body: 'just words' });
});

test('no word is lost when an AI uses tables, pictures or HTML', () => {
	const d = toDraft('Title: T\n\n| Egg | Salt |\n|---|---|\n| three | pinch |\n\n![photo](https://a.b/c.png)\n\nCO<sub>2</sub> & <b>fat</b>\n\n> quote\n\n---\n\nend', labels);
	const all = d.rich + d.body;
	for (const w of ['Egg', 'Salt', 'three', 'pinch', 'fat', 'quote', 'end']) expect(all, w).toContain(w);
});

test('a picture is kept, and only real picture data is shown', () => {
	const src = 'data:image/png;base64,iVBORw0KGgo=';
	const doc = { type: 'doc', content: [{ type: 'image', attrs: { src } }, { type: 'paragraph' }] };
	const saved = toSaved(doc);
	expect(JSON.parse(saved.rich)).toEqual(doc);
	expect(toDoc(saved)).toEqual(doc);
	expect(picture(src)).toBe(src);
	for (const bad of ['https://example.com/a.png', 'data:image/svg+xml;base64,PHN2Zz4=', 'data:text/html;base64,AAAA', null]) expect(picture(bad)).toBe(null);
});

test('a note that starts with a picture opens with the cursor beside it, so typing does not replace it', () => {
	const image = { type: 'image', attrs: { src: 'data:image/png;base64,iVBORw0KGgo=' } };
	const at = (...content: object[]) => firstCursor(getSchema(extensions()).nodeFromJSON(doc(...content))).toJSON();
	expect(at(image, { type: 'paragraph' })).toEqual({ type: 'text', anchor: 2, head: 2 });
	expect(at(image, image)).toEqual({ type: 'gapcursor', pos: 0 });
	expect(at(p(t('x')), image)).toEqual({ type: 'text', anchor: 1, head: 1 });
});
