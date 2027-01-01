<script lang="ts">
	import {
		AlignCenter, AlignJustify, AlignLeft, AlignRight, Baseline, Bold, ChevronDown, Highlighter, ImagePlus, IndentDecrease, IndentIncrease, Italic, Link, List, ListChecks,
		ListOrdered, Minus, PaintRoller, Plus, Redo2, RemoveFormatting, Strikethrough, Subscript, Superscript, Underline, Undo2, UnfoldVertical
	} from '@lucide/svelte';
	import { openUrl } from '@tauri-apps/plugin-opener';
	import { Editor } from '@tiptap/core';
	import { onDestroy, onMount, tick } from 'svelte';
	import { t } from './i18n.svelte';
	import { kw } from './kw.svelte';
	import { ALIGN, BULLETS, COLORS, FONTS, LINES, NUMBERS, addPictures, block, clear, extensions, firstCursor, indent, listLook, sizeOf, style, toDoc, toSaved, webAddress, type Saved } from './rich';

	type Props = { start: Saved; fallback: string; readonly: boolean; onchange: (s: Saved) => void };
	let { start, fallback, readonly, onchange }: Props = $props();
	type Panel = 'style' | 'font' | 'color' | 'mark' | 'link' | 'align' | 'line' | 'bullets' | 'numbers';
	const BLOCKS = ['Normal text', 'Heading 1', 'Heading 2', 'Heading 3', 'Heading 4', 'Quote', 'Code'];
	const aligns = { left: AlignLeft, center: AlignCenter, right: AlignRight, justify: AlignJustify };

	let box: HTMLDivElement;
	let files: HTMLInputElement;
	let menu = $state<HTMLDivElement>();
	let e = $state.raw<Editor>();
	/** Changes with each step of the editor, so the buttons show what is under the cursor. */
	let step = $state(0);
	let panel = $state<{ name: Panel; css: string } | null>(null);
	let href = $state('');
	let badLink = $state(false);
	let paint = $state.raw<{ marks: readonly { type: { name: string }; attrs: Record<string, unknown> }[]; block: Record<string, unknown> } | null>(null);

	onMount(() => {
		const editor = new Editor({
			element: box,
			extensions: extensions(() => openLink()),
			content: toDoc(start, fallback),
			editable: !readonly,
			editorProps: {
				attributes: { role: 'textbox', 'aria-multiline': 'true', 'aria-label': t('Text'), autocapitalize: 'sentences', class: 'doc' },
				handleDOMEvents: { mouseup: () => (setTimeout(applyPaint), false) },
				handlePaste: (_, event) => {
					const d = event.clipboardData;
					// Office programs copy a picture of the text beside the text. There, the text is meant.
					return !d?.getData('text/plain') && insert(d?.files);
				},
				handleDrop: (view, event, _, moved) => !moved && insert(event.dataTransfer?.files, view.posAtCoords({ left: event.clientX, top: event.clientY })?.pos),
				handleClick: (_, __, event) => {
					const a = (event.target as HTMLElement).closest('a');
					if (!a || readonly) return false;
					if (event.ctrlKey || event.metaKey) void visit(a.href);
					else setTimeout(() => openLink(a));
					return false;
				}
			},
			onUpdate: ({ editor }) => onchange(toSaved(editor.getJSON())),
			onTransaction: () => step++
		});
		editor.view.dispatch(editor.state.tr.setSelection(firstCursor(editor.state.doc)));
		e = editor;
		if (soon) focus();
	});
	onDestroy(() => e?.destroy());

	/** At once. The command of the library waits for the next frame, and the first letters would be lost. */
	export function focus() {
		if (e) e.view.focus();
		else soon = true;
	}
	let soon = false;
	/** Shows a version from outside. The cursor stays where it was. */
	export function show(s: Saved, text: string) {
		if (!e) return;
		const { from, to } = e.state.selection;
		e.commands.setContent(toDoc(s, text), { emitUpdate: false });
		const end = e.state.doc.content.size;
		e.commands.setTextSelection({ from: Math.min(from, end), to: Math.min(to, end) });
	}

	const now = $derived.by(() => {
		void step;
		if (!e) return null;
		const t = e.getAttributes('textStyle');
		const b = e.getAttributes(e.isActive('heading') ? 'heading' : 'paragraph');
		const level = e.getAttributes('heading').level as number | undefined;
		return {
			on: (name: string) => e!.isActive(name),
			kind: e.isActive('codeBlock') ? 6 : e.isActive('blockquote') ? 5 : (level ?? 0),
			font: (t.font as string) ?? '', size: sizeOf(e), color: (t.color as string) ?? '', mark: (t.mark as string) ?? '',
			align: ((b.align as string) ?? 'left') as keyof typeof aligns, line: b.line as number | undefined,
			undo: e.can().undo(), redo: e.can().redo(), blank: e.isEmpty
		};
	});
	const Align = $derived(aligns[now?.align ?? 'left']);

	/** Returns true when there are pictures, so the editor leaves them to this. */
	function insert(list?: FileList | null, at?: number) {
		const found = [...(list ?? [])].filter((f) => f.type.startsWith('image/'));
		if (!e || readonly || !found.length) return false;
		void addPictures(e, found, at).then((wrong) => wrong && kw.say(t(wrong), { bad: true }));
		return true;
	}

	async function toggle(name: Panel, event: Event) {
		if (panel?.name === name) return (panel = null);
		await place(name, event.currentTarget as HTMLElement);
		// With the keyboard, the next Tab must reach the menu. With a finger, the phone keyboard must stay open.
		if ((event as MouseEvent).detail === 0) menu?.querySelector('button')?.focus();
	}
	async function place(name: Panel, near: HTMLElement) {
		const r = near.getBoundingClientRect();
		panel = { name, css: 'visibility: hidden' };
		await tick();
		const m = menu!.getBoundingClientRect();
		const left = Math.max(8, Math.min(r.left, innerWidth - m.width - 8));
		const top = r.bottom + 6 + m.height < innerHeight ? r.bottom + 6 : Math.max(8, r.top - 6 - m.height);
		panel = { name, css: `left: ${left}px; top: ${top}px` };
	}
	const run = (work: (e: Editor) => unknown) => {
		if (!e) return;
		e.view.focus();
		work(e);
		panel = null;
	};

	function setKind(i: number) {
		run((e) => {
			const c = e.chain().focus();
			// Out of a quote or code first, so the kinds do not pile up.
			if (now?.kind === 5) c.lift('blockquote');
			if (i === 0) c.setParagraph();
			else if (i <= 4) c.setHeading({ level: i as 1 | 2 | 3 | 4 });
			else if (i === 5) { if (now?.kind !== 5) c.setParagraph().wrapIn('blockquote'); }
			else c.setCodeBlock();
			c.run();
		});
	}

	function copyPaint() {
		if (!e) return;
		if (paint) return (paint = null);
		const { align = null, line = null } = e.getAttributes(e.isActive('heading') ? 'heading' : 'paragraph');
		paint = { marks: e.state.selection.$from.marksAcross(e.state.selection.$to) ?? e.state.selection.$from.marks(), block: { align, line } };
		e.commands.focus();
	}
	function applyPaint() {
		if (!e || !paint || e.state.selection.empty) return;
		const { marks, block: b } = paint;
		paint = null;
		const c = e.chain().focus().unsetAllMarks();
		for (const m of marks) if (m.type.name !== 'link') c.setMark(m.type.name, m.attrs);
		c.updateAttributes('paragraph', b).updateAttributes('heading', b).run();
	}

	async function openLink(at?: HTMLElement) {
		if (!e) return;
		href = e.getAttributes('link').href ?? '';
		badLink = false;
		await place('link', at ?? box.parentElement!.querySelector('[data-link]')!);
		if (!at) menu?.querySelector('input')?.select();
	}
	function saveLink(event: Event) {
		event.preventDefault();
		const url = webAddress(href);
		if (!url) return (badLink = true);
		run((e) => {
			const text = e.state.selection.empty && !e.isActive('link');
			if (text) e.chain().focus().insertContent({ type: 'text', text: href.trim(), marks: [{ type: 'link', attrs: { href: url } }] }).unsetMark('link').run();
			else e.chain().focus().extendMarkRange('link').setLink({ href: url }).run();
		});
	}
	async function visit(url: string) {
		panel = null;
		const safe = webAddress(url);
		if (safe) await kw.attempt(() => openUrl(safe));
	}

	function keys(event: KeyboardEvent) {
		if (event.key !== 'Escape' || !panel) return;
		event.stopPropagation();
		panel = null;
		focus();
	}
	// A button must not take the focus: the selection would fade and the phone would close its keyboard.
	const hold = (event: MouseEvent) => { if (!(event.target as HTMLElement).closest('input')) event.preventDefault(); };
</script>

<svelte:window onpointerdown={(event) => { if (panel && !(event.target as HTMLElement).closest('.menu, [aria-haspopup]')) panel = null; }} onresize={() => { if (panel?.name !== 'link') panel = null; }} />

{#snippet tool(Icon: typeof Bold, label: string, run: () => unknown, pressed?: boolean, off = false)}
	<button class="tool" aria-label={t(label)} title={t(label)} aria-pressed={pressed} disabled={off} onclick={run}><Icon size={18} strokeWidth={1.75} /></button>
{/snippet}
{#snippet opens(name: Panel, label: string, Icon: typeof Bold, swatch?: string)}
	<button class="tool" aria-label={t(label)} title={t(label)} aria-haspopup="true" aria-expanded={panel?.name === name} onclick={(ev) => toggle(name, ev)}>
		<Icon size={18} strokeWidth={1.75} />{#if swatch !== undefined}<i class="swatch" style:background={swatch}></i>{/if}
	</button>
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="text" onkeydown={keys}>
	{#if !readonly && e && now}
		<!-- svelte-ignore a11y_interactive_supports_focus -->
		<div class="tools" role="toolbar" aria-label={t('Format')} onmousedown={hold}>
			{@render tool(Undo2, 'Undo (Ctrl Z)', () => e?.chain().focus().undo().run(), undefined, !now.undo)}
			{@render tool(Redo2, 'Redo (Ctrl Y)', () => e?.chain().focus().redo().run(), undefined, !now.redo)}
			{@render tool(PaintRoller, 'Copy the format, then select the text that gets it', copyPaint, !!paint)}
			<hr />
			<button class="tool wide" aria-label={t('Style: {name}', { name: t(BLOCKS[now.kind]) })} aria-haspopup="true" aria-expanded={panel?.name === 'style'} onclick={(ev) => toggle('style', ev)}><span>{t(BLOCKS[now.kind])}</span><ChevronDown size={14} /></button>
			<button class="tool wide" aria-label={t('Font: {name}', { name: now.font || 'Figtree' })} aria-haspopup="true" aria-expanded={panel?.name === 'font'} onclick={(ev) => toggle('font', ev)}><span>{now.font || 'Figtree'}</span><ChevronDown size={14} /></button>
			<hr />
			{@render tool(Minus, 'Smaller text (Ctrl Shift ,)', () => e && style(e, { size: now!.size - 1 }))}
			<input class="size" inputmode="numeric" aria-label={t('Font size')} value={now.size} onchange={(ev) => { const n = parseInt(ev.currentTarget.value); if (e && n) style(e, { size: n }); ev.currentTarget.value = String(now?.size); }} />
			{@render tool(Plus, 'Bigger text (Ctrl Shift .)', () => e && style(e, { size: now!.size + 1 }))}
			<hr />
			{@render tool(Bold, 'Bold (Ctrl B)', () => e?.chain().focus().toggleBold().run(), now.on('bold'))}
			{@render tool(Italic, 'Italic (Ctrl I)', () => e?.chain().focus().toggleItalic().run(), now.on('italic'))}
			{@render tool(Underline, 'Underline (Ctrl U)', () => e?.chain().focus().toggleUnderline().run(), now.on('underline'))}
			{@render tool(Strikethrough, 'Strikethrough (Alt Shift 5)', () => e?.chain().focus().toggleStrike().run(), now.on('strike'))}
			{@render opens('color', 'Text color', Baseline, now.color ? `var(--t-${now.color})` : 'var(--ink)')}
			{@render opens('mark', 'Highlight color', Highlighter, now.mark ? `var(--h-${now.mark})` : 'transparent')}
			<hr />
			<button class="tool" data-link aria-label={t('Link (Ctrl K)')} title={t('Link (Ctrl K)')} aria-haspopup="true" aria-pressed={now.on('link')} onclick={() => (panel?.name === 'link' ? (panel = null) : openLink())}><Link size={18} strokeWidth={1.75} /></button>
			{@render tool(ImagePlus, 'Picture', () => files.click())}
			{@render opens('align', 'Align', Align)}
			{@render opens('line', 'Line spacing', UnfoldVertical)}
			<hr />
			{@render tool(ListChecks, 'Checklist (Ctrl Shift 9)', () => e?.chain().focus().toggleTaskList().run(), now.on('taskList'))}
			<span class="pair">{@render tool(List, 'Bulleted list (Ctrl Shift 8)', () => e?.chain().focus().toggleBulletList().run(), now.on('bulletList'))}{@render opens('bullets', 'Bullets', ChevronDown)}</span>
			<span class="pair">{@render tool(ListOrdered, 'Numbered list (Ctrl Shift 7)', () => e?.chain().focus().toggleOrderedList().run(), now.on('orderedList'))}{@render opens('numbers', 'Number format', ChevronDown)}</span>
			{@render tool(IndentDecrease, 'Less indent (Ctrl [)', () => e && indent(e, -1))}
			{@render tool(IndentIncrease, 'More indent (Ctrl ])', () => e && indent(e, 1))}
			<hr />
			{@render tool(Superscript, 'Superscript (Ctrl .)', () => e?.chain().focus().unsetSubscript().toggleSuperscript().run(), now.on('superscript'))}
			{@render tool(Subscript, 'Subscript (Ctrl ,)', () => e?.chain().focus().unsetSuperscript().toggleSubscript().run(), now.on('subscript'))}
			{@render tool(RemoveFormatting, 'Clear the format (Ctrl \\)', () => e && clear(e))}
		</div>
	{/if}
	<input type="file" accept="image/*" multiple hidden bind:this={files} onchange={() => { insert(files.files); files.value = ''; }} />
	<!-- A link must not replace the app with a web page. -->
	<!-- svelte-ignore a11y_click_events_have_key_events -->
	<div class={['paper', { blank: now?.blank && !readonly, painting: !!paint }]} bind:this={box} onclick={(ev) => { if ((ev.target as HTMLElement).closest('a')) ev.preventDefault(); else if (ev.target === box && !readonly) e?.commands.focus('end'); }}></div>

	{#if panel && now}
		<div class="menu" bind:this={menu} style={panel.css} onmousedown={hold}>
			{#if panel.name === 'style'}
				{#each BLOCKS as b, i (b)}<button class="item" aria-pressed={now.kind === i} onclick={() => setKind(i)}><span class="k{i}">{t(b)}</span></button>{/each}
			{:else if panel.name === 'font'}
				<div class="long">
					<button class="item" aria-pressed={!now.font} onclick={() => run((e) => style(e, { font: null }))}>Figtree</button>
					{#each Object.entries(FONTS) as [name, css] (name)}<button class="item" aria-pressed={now.font === name} style:font-family={css} onclick={() => run((e) => style(e, { font: name }))}>{name}</button>{/each}
				</div>
			{:else if panel.name === 'color' || panel.name === 'mark'}
				{const kind = $derived(panel.name)}
				<div class="grid">
					{#each COLORS as c (c)}<button class="dot" aria-label={t(c)} title={t(c)} aria-pressed={now[kind] === c} style:background="var(--{kind === 'color' ? 't' : 'h'}-{c})" onclick={() => run((e) => style(e, { [kind]: c }))}></button>{/each}
				</div>
				<button class="item" onclick={() => run((e) => style(e, { [kind]: null }))}>{kind === 'color' ? t('Normal color') : t('No highlight')}</button>
			{:else if panel.name === 'align'}
				<div class="line">{#each ALIGN as a (a)}{const Icon = $derived(aligns[a as keyof typeof aligns])}<button class="tool" aria-label={t('Align: {name}', { name: t(a) })} title={t(a)} aria-pressed={now.align === a} onclick={() => run((e) => block(e, { align: a }))}><Icon size={18} strokeWidth={1.75} /></button>{/each}</div>
			{:else if panel.name === 'line'}
				<button class="item" aria-pressed={!now.line} onclick={() => run((e) => block(e, { line: null }))}>{t('Normal')}</button>
				{#each LINES as l (l)}<button class="item" aria-pressed={now.line === l} onclick={() => run((e) => block(e, { line: l }))}>{{ 1: t('Single'), 2: t('Double') }[l] ?? l}</button>{/each}
			{:else if panel.name === 'numbers'}
				{#each Object.entries(NUMBERS) as [k, sample] (k)}<button class="item" onclick={() => run((e) => listLook(e, 'orderedList', k))}>{sample}</button>{/each}
			{:else if panel.name === 'bullets'}
				{#each Object.entries(BULLETS) as [k, sample] (k)}<button class="item spaced" aria-label={t(k)} onclick={() => run((e) => listLook(e, 'bulletList', k))}>{sample}</button>{/each}
			{:else}
				<form class="link" onsubmit={saveLink}>
					<input class="field" bind:value={href} aria-label={t('Address')} placeholder={t('Paste or type an address')} autocomplete="off" autocapitalize="off" spellcheck="false" inputmode="url" oninput={() => (badLink = false)} />
					{#if badLink}<p class="error small">{t('Write a web or mail address, like example.com')}</p>{/if}
					<div class="line">
						<button class="btn main">{t('Apply')}</button>
						{#if now.on('link')}
							<button type="button" class="btn" onclick={() => visit(href)}>{t('Open')}</button>
							<button type="button" class="btn" onclick={() => run((e) => e.chain().focus().extendMarkRange('link').unsetLink().run())}>{t('Remove')}</button>
						{/if}
					</div>
				</form>
			{/if}
		</div>
	{/if}
</div>

<style>
	.text { flex: 1; min-height: 0; display: flex; flex-direction: column; }
	.tools { display: flex; flex-wrap: wrap; align-items: center; gap: 2px; margin: 4px max(12px, calc(var(--side) - 8px)) 0; padding: 4px 8px; border-radius: 16px; background: var(--raised); }
	.tools hr { width: 1px; height: 20px; margin: 0 4px; border: 0; background: var(--line); flex: none; }
	.tool { position: relative; display: inline-flex; align-items: center; justify-content: center; gap: 4px; min-width: 32px; height: 32px; flex: none; border-radius: 8px; color: var(--ink-2); transition: background-color 140ms var(--ease); }
	.tool:hover:not(:disabled), .tool[aria-expanded='true'] { background: color-mix(in srgb, var(--raised), var(--ink) 10%); color: var(--ink); }
	.tool[aria-pressed='true'] { background: var(--leaf-wash); color: var(--leaf-ink); }
	.tool:disabled { opacity: 0.4; }
	.wide { padding: 0 8px; font-size: 14px; }
	.wide span { width: 88px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; text-align: left; }
	.pair { display: inline-flex; flex: none; }
	.pair .tool + .tool { min-width: 20px; }
	.swatch { position: absolute; bottom: 4px; left: 8px; right: 8px; height: 3px; border-radius: 2px; }
	.size { width: 36px; height: 28px; flex: none; text-align: center; border: 1px solid var(--control); border-radius: 6px; background: var(--paper); font-size: 14px; font-variant-numeric: tabular-nums; padding: 0; }
	.paper { flex: 1; min-height: 0; overflow-y: auto; cursor: text; }
	.painting :global(.doc) { cursor: copy; }

	.menu { position: fixed; z-index: 5; min-width: 128px; max-width: calc(100vw - 16px); padding: 6px; border-radius: 12px; background: var(--paper); border: 1px solid var(--line); box-shadow: var(--shadow); }
	.long { max-height: min(360px, 50vh); overflow-y: auto; }
	.item { display: block; width: 100%; min-height: 36px; padding: 4px 12px; border-radius: 8px; text-align: left; white-space: nowrap; }
	.item:hover { background: var(--raised); }
	.item[aria-pressed='true'] { background: var(--leaf-wash); color: var(--leaf-ink); }
	.spaced { word-spacing: 12px; }
	.k1 { font-size: 24px; font-weight: 600; } .k2 { font-size: 20px; font-weight: 600; } .k3 { font-size: 17px; font-weight: 600; } .k4 { font-weight: 600; }
	.k5 { border-left: 3px solid var(--leaf); padding-left: 8px; } .k6 { font-family: 'Roboto Mono Variable', monospace; font-size: 14px; }
	.grid { display: grid; grid-template-columns: repeat(5, 36px); gap: 4px; padding: 4px; }
	.dot { width: 36px; height: 36px; border-radius: 50%; border: 4px solid var(--paper); box-shadow: inset 0 0 0 1px var(--line); }
	.dot:hover, .dot[aria-pressed='true'] { border-color: var(--raised); }
	.dot[aria-pressed='true'] { outline: 2px solid var(--leaf-ink); }
	.line { display: flex; gap: 4px; }
	.link { display: grid; gap: 8px; width: min(320px, calc(100vw - 30px)); padding: 4px; }

	.paper :global(.doc) { min-height: 100%; padding: 12px var(--side) 64px; outline: none; font-size: 12pt; line-height: 1.65; white-space: pre-wrap; overflow-wrap: anywhere; tab-size: 4; }
	.paper :global(.doc > *) { margin-block: 0; }
	.blank :global(.doc > p:only-child::before) { content: 'Write here'; color: var(--ink-3); float: left; height: 0; pointer-events: none; }
	.paper :global(.doc > :is(h1, h2, h3, h4)) { line-height: 1.3; font-weight: 600; margin: 0.8em 0 0.2em; }
	.paper :global(.doc > :first-child) { margin-top: 0; }
	.paper :global(h1) { font-size: 20pt; } .paper :global(h2) { font-size: 16pt; } .paper :global(h3) { font-size: 14pt; } .paper :global(h4) { font-size: 12pt; }
	.paper :global(a) { color: var(--leaf-ink); text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
	.paper :global(blockquote) { margin: 8px 0; padding-left: 16px; border-left: 3px solid var(--leaf); color: var(--ink-2); }
	.paper :global(code) { font-family: 'Roboto Mono Variable', monospace; font-size: 0.9em; background: var(--raised); border-radius: 4px; padding: 1px 4px; }
	.paper :global(pre) { margin: 8px 0; padding: 12px 16px; border-radius: 8px; background: var(--raised); overflow-x: auto; white-space: pre; }
	.paper :global(pre code) { background: none; padding: 0; }
	.paper :global(.doc hr) { border: 0; border-top: 1px solid var(--control); margin: 16px 0; }
	.paper :global(.doc img) { display: block; max-width: 100%; max-height: 70vh; margin: 8px 0; border-radius: 8px; }
	.paper :global(.doc :is(hr, img).ProseMirror-selectednode) { outline: 2px solid var(--leaf-ink); }

	/* The numbers and bullets come from here and not from the browser, because browsers have no "1)" and no "1.1.". */
	.paper :global(:is(ul, ol)) { list-style: none; margin: 0; padding-left: 2em; --b: '•'; --e: '.'; }
	.paper :global(li > *) { margin-block: 0; }
	.paper :global(li) { position: relative; }
	.paper :global(:is(ul, ol):not([data-type]) > li::before) { position: absolute; right: 100%; margin-right: 0.5em; white-space: nowrap; color: var(--ink-2); }
	.paper :global(ul:not([data-type]) > li::before) { content: var(--b); }
	.paper :global(ol) { counter-reset: n; --s: decimal; }
	.paper :global(ol > li) { counter-increment: n; }
	.paper :global(ol > li::before) { content: counter(n, var(--s)) var(--e); font-variant-numeric: tabular-nums; }
	.paper :global(ol ol) { --s: lower-alpha; } .paper :global(ol ol ol) { --s: lower-roman; } .paper :global(ol ol ol ol) { --s: decimal; }
	.paper :global([data-numbers='paren']), .paper :global([data-numbers='paren'] ol) { --e: ')'; }
	.paper :global([data-numbers='upper']) { --s: upper-alpha; }
	.paper :global([data-numbers='roman']) { --s: upper-roman; } .paper :global([data-numbers='roman'] ol) { --s: upper-alpha; } .paper :global([data-numbers='roman'] ol ol) { --s: decimal; }
	.paper :global([data-numbers='zero']) { --s: decimal-leading-zero; }
	.paper :global(ol[data-numbers='outline'] > li::before), .paper :global([data-numbers='outline'] ol > li::before) { content: counters(n, '.') '.'; }
	.paper :global(ul ul) { --b: '◦'; } .paper :global(ul ul ul) { --b: '▪'; }
	.paper :global([data-bullets='diamond']) { --b: '❖'; } .paper :global([data-bullets='diamond'] ul) { --b: '➢'; } .paper :global([data-bullets='diamond'] ul ul) { --b: '▪'; }
	.paper :global([data-bullets='arrow']) { --b: '➔'; } .paper :global([data-bullets='arrow'] ul) { --b: '◆'; } .paper :global([data-bullets='arrow'] ul ul) { --b: '•'; }
	.paper :global([data-bullets='star']) { --b: '★'; } .paper :global([data-bullets='star'] ul) { --b: '◦'; } .paper :global([data-bullets='star'] ul ul) { --b: '▪'; }
	.paper :global(ul[data-type='taskList']) { padding-left: 0; }
	.paper :global(ul[data-type='taskList'] > li) { display: flex; gap: 10px; }
	.paper :global(li > label) { flex: none; display: inline-grid; place-items: center; height: 1.65em; }
	.paper :global(li > label input) { appearance: none; width: 20px; height: 20px; margin: 0; border: 2px solid var(--control); border-radius: 6px; cursor: pointer; }
	.paper :global(li > label input:checked) { border-color: var(--leaf); background: var(--leaf) center / 14px url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 14 14' fill='none' stroke='%2310220a' stroke-width='2.5' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='m3 7.5 3 3 5-6.5'/%3E%3C/svg%3E"); }
	.paper :global(li > label span) { display: none; }
	.paper :global(li > div) { flex: 1; min-width: 0; }
	.paper :global(li[data-checked='true'] > div > p) { color: var(--ink-3); text-decoration: line-through; }

	@media (max-width: 760px) {
		.text { flex-direction: column-reverse; }
		/* One row above the keyboard, as in Docs on a phone. */
		.tools { flex-wrap: nowrap; overflow-x: auto; scrollbar-width: none; margin: 0; padding: 4px 8px calc(4px + var(--bottom)); border-radius: 0; border-top: 1px solid var(--line); }
		/* The row shows eight tools without a swipe, so the ones for each day come first. */
		.tool:is([aria-label^='Undo'], [aria-label^='Redo']) { order: -2; }
		.tool:is([aria-label^='Bold'], [aria-label^='Italic'], [aria-label^='Underline'], [aria-label^='Checklist'], [aria-label='Picture']), .pair { order: -1; }
		.tool { min-width: 44px; height: 44px; }
		.pair .tool + .tool { min-width: 32px; }
		.swatch { bottom: 8px; left: 13px; right: 13px; }
		.size { width: 44px; height: 36px; font-size: 16px; }
		.item { min-height: 44px; }
		.grid { grid-template-columns: repeat(5, 44px); }
		.dot { width: 44px; height: 44px; }
	}
</style>
