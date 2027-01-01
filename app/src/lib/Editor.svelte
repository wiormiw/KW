<script lang="ts">
	import { ArrowLeft, Pin, RotateCcw, Trash2, X } from '@lucide/svelte';
	import { onDestroy, onMount } from 'svelte';
	import { api, type Note } from './api';
	import { t, told } from './i18n.svelte';
	import { kw } from './kw.svelte';
	import { Saver, type Fields, type SaveState } from './saver';
	import type Text from './Text.svelte';
	import Tick from './Tick.svelte';

	const start = kw.route.note!;
	const blank: Fields = { title: '', body: '', rich: '', label_id: kw.label(kw.route.label)?.id ?? '', due: '', done: false, pinned: false };
	const from = (n: Note): Fields => ({ title: n.title, body: n.rich ? '' : n.body, rich: n.rich, label_id: n.label_id ?? '', due: n.due ?? '', done: n.done, pinned: n.pinned });

	let f = $state<Fields>({ ...blank });
	let status = $state<SaveState>('saved');
	let error = $state('');
	let gone = $state(false);
	let deleted = $state(false);
	let ready = $state(start === 'new');
	let titleBox = $state<HTMLInputElement>();
	let text = $state<Text>();
	/** The text without its format, in case that this version cannot read the format. */
	let plain = $state('');
	let saver = make(start === 'new' ? null : start, blank);
	const label = $derived(kw.label(f.label_id));

	function make(id: string | null, fields: Fields) {
		const backend = {
			create: async (x: Fields) => {
				const n = await api.create(x);
				kw.named(n.id);
				kw.changed();
				return n.id;
			},
			patch: async (id: string, p: Record<string, unknown>) => {
				await api.patch(id, p);
				kw.changed();
			}
		};
		return new Saver(backend, id, fields, (s, e) => ((status = s), (error = e ? told(e) : '')));
	}

	async function refresh() {
		if (!saver.id) return;
		const n = await api.note(saver.id).catch(() => null);
		if (!n) return;
		deleted = n.deleted;
		if (!saver.refresh(from(n))) return;
		const other = f.body !== saver.fields.body || f.rich !== saver.fields.rich;
		f = { ...saver.fields };
		// Setting the same text again would move the cursor.
		if (other) text?.show(f, n.body);
	}

	onMount(async () => {
		kw.flush = async () => (await saver.flush(), status !== "failed");
		kw.refreshEditor = () => void refresh();
		if (start === 'new') return titleBox?.focus();
		const n = await api.note(start).catch((e) => ((error = told(e)), null));
		if (!n) return (gone = true);
		saver = make(n.id, from(n));
		f = from(n);
		plain = n.body;
		deleted = n.deleted;
		ready = true;
	});

	onDestroy(() => {
		const mine = saver;
		kw.flush = async () => true;
		kw.refreshEditor = () => {};
		void mine.flush().then(() => {
			if (mine.dirty && mine.id) kw.say(t('The last change was not saved'), { bad: true, action: t('Try again'), run: () => void mine.flush() });
			// A note without any text is not a note.
			else if (mine.id && mine.blank && !deleted && !gone) void api.setDeleted(mine.id, true).then(() => kw.changed());
		});
	});

	// A click on the words opens the calendar too. Android does that by itself, and some web views have no calendar to open.
	const pick = (e: MouseEvent & { currentTarget: HTMLInputElement }) => {
		if (!kw.phone) try { e.currentTarget.showPicker(); } catch { /* typing works */ }
	};
	const set = (part: Partial<Fields>) => {
		Object.assign(f, part);
		saver.change(part);
	};
	/** Enter came before the editor was loaded. */
	let early = false;
	$effect(() => { if (text && early) { early = false; text.focus(); } });
	function enter(e: KeyboardEvent) {
		// Enter also confirms a word in Japanese and other input methods.
		if (e.key !== 'Enter' || e.isComposing) return;
		e.preventDefault();
		if (text) text.focus();
		else early = true;
	}
	async function remove() {
		await saver.flush();
		if (saver.id) await kw.trash(saver.id);
		else kw.close();
	}
	async function bringBack() {
		await kw.restore(saver.id!);
		kw.close();
	}
</script>

<section class="editor" aria-label={t('Note')}>
	<header>
		<button class="icon back" aria-label={t('Back to the list')} onclick={() => history.back()}><ArrowLeft size={20} strokeWidth={1.5} /></button>
		{#if ready && deleted}
			<span class="quiet grow">{t('In the trash')}</span>
			<button class="btn" onclick={bringBack}><RotateCcw size={16} strokeWidth={1.5} />{t('Put back')}</button>
		{:else if ready}
			<select class="label" value={f.label_id && label ? f.label_id : ''} onchange={(e) => set({ label_id: e.currentTarget.value })} aria-label={t('Label')}>
				<option value="">{t('No label')}</option>
				{#each kw.labels as l (l.id)}<option value={l.id}>{l.name}</option>{/each}
			</select>
			{#if label?.checkable || f.due}
				<span class={['due', { empty: !f.due }]}>
					<label><span>{f.due ? t('Due') : t('Due date')}</span><input type="date" aria-label={t('Due date')} min="1900-01-01" max="9999-12-31" value={f.due} onclick={pick} onchange={(e) => set({ due: e.currentTarget.value })} /></label>
					{#if f.due}<button class="icon" aria-label={t('Remove the due date')} onclick={() => set({ due: '' })}><X size={16} strokeWidth={1.5} /></button>{/if}
				</span>
			{/if}
			<span class={['grow state small', { error: status === 'failed' }]} role="status" title={error}>
				{#if status === 'failed'}{t('Not saved')} <button class="again" onclick={() => saver.flush()}>{t('Try again')}</button>{:else if status === 'waiting'}{t('Saving')}{/if}
			</span>
			<button class="icon" aria-label={t('Pin to the top')} title={t('Pin to the top')} aria-pressed={f.pinned} onclick={() => set({ pinned: !f.pinned })}><Pin size={18} strokeWidth={1.5} /></button>
			<button class="icon" aria-label={t('Move to trash')} title={t('Move to trash')} onclick={remove}><Trash2 size={18} strokeWidth={1.5} /></button>
		{/if}
	</header>
	{#if gone}
		<p class="missing quiet">{error || t('This note is not here any more.')}</p>
	{:else if ready}
		<div class="title">
			{#if label?.checkable && !deleted}<Tick done={f.done} label={t('Done')} onchange={(done) => set({ done })} />{/if}
			<input bind:this={titleBox} value={f.title} oninput={(e) => set({ title: e.currentTarget.value })} onkeydown={enter} maxlength="500" placeholder={t('Title')} aria-label={t('Title')} readonly={deleted} enterkeyhint="next" autocapitalize="sentences" />
		</div>
		{#if status === 'failed' && error}<p class="missing error small">{error}</p>{/if}
		{#await import('./Text.svelte') then { default: Text }}
			<Text bind:this={text} start={{ body: f.body, rich: f.rich }} fallback={plain} readonly={deleted} onchange={set} />
		{/await}
	{/if}
</section>

<style>
	.editor { --side: max(32px, calc((100% - 720px) / 2)); display: flex; flex-direction: column; min-width: 0; min-height: 0; background: var(--paper); }
	header { display: flex; align-items: center; gap: 8px; min-height: 68px; padding: 16px 20px; }
	.back { display: none; }
	.grow { flex: 1; min-width: 0; text-align: right; }
	.state { color: var(--ink-3); white-space: nowrap; }
	.state.error { color: var(--bad); }
	.again { text-decoration: underline; text-underline-offset: 3px; font-weight: 500; }
	select, .due { height: 36px; border-radius: 8px; background-color: var(--raised); border: 0; padding: 0 10px; max-width: 180px; }
	select { padding-right: 32px; text-overflow: ellipsis; }
	.due, .due label { display: inline-flex; align-items: center; gap: 8px; max-width: none; color: var(--ink-2); }
	.due { position: relative; }
	.due .icon { width: 28px; height: 28px; margin-right: -6px; }
	/* WebKit shows today in an empty date field, which looks like a due date. So an empty one only shows its name. */
	.due.empty:not(:focus-within) input { position: absolute; inset: 0; width: 100%; height: 100%; opacity: 0; cursor: pointer; }
	.due input { border: 0; background: none; color: var(--ink); min-width: 0; font-variant-numeric: tabular-nums; }
	.due:focus-within { outline: 2px solid var(--leaf-ink); }
	.due input:focus-visible { outline: none; }
	.title { display: flex; align-items: center; gap: 12px; padding: 8px var(--side) 4px; }
	.title input { flex: 1; min-width: 0; border: 0; padding: 4px 0; background: none; outline: none; font: 600 28px/1.25 var(--display); }
	.missing { padding: 8px var(--side); }
	@media (max-width: 760px) {
		.editor { --side: 16px; }
		/* Two rows: the buttons, then the label and the date. In one row the last button falls off a narrow phone. */
		header { flex-wrap: wrap; padding: calc(8px + var(--top)) 8px 8px; }
		header > .grow { flex: 1 0 calc(100% - 160px); }
		select, .due { order: 1; }
		select { margin-left: 8px; }
		.back { display: inline-grid; }
		select, .due { height: 44px; }
		.due:not(.empty) label > span { display: none; }
		.due .icon { width: 44px; height: 44px; margin-right: -10px; }
		.title input { font-size: 22px; }
	}
</style>
