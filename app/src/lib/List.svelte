<script lang="ts">
	import { Pin, Plus, RefreshCw, Search, X } from '@lucide/svelte';
	import { api } from './api';
	import { t } from './i18n.svelte';
	import { kw } from './kw.svelte';
	import Garden from './Garden.svelte';
	import Leaf from './Leaf.svelte';
	import Teacher from './Teacher.svelte';
	import Tick from './Tick.svelte';
	import { ago, dueWords } from './words';

	let box: HTMLInputElement;
	let timer: ReturnType<typeof setTimeout>;
	const trash = $derived(kw.route.place === 'trash');
	const here = $derived(kw.label(kw.route.label));
	const title = $derived(trash ? t('Trash') : (here?.name ?? (kw.route.label ? t('No label') : t('All notes'))));

	function typed() {
		clearTimeout(timer);
		timer = setTimeout(() => void kw.load(), 80);
	}
	function clear() {
		kw.query = '';
		void kw.load();
		box.focus();
	}
	/** Up and down move between the notes. */
	function keys(e: KeyboardEvent) {
		if ((e.key !== 'ArrowDown' && e.key !== 'ArrowUp') || !(e.target as HTMLElement).matches('.rows .open, #search')) return;
		const all = [...document.querySelectorAll<HTMLElement>('.rows .open')];
		const next = all[all.indexOf(document.activeElement as HTMLElement) + (e.key === 'ArrowDown' ? 1 : -1)];
		if (!next && e.key === 'ArrowDown') return;
		e.preventDefault();
		(next ?? box).focus();
	}
	function bottom(el: HTMLElement) {
		const see = new IntersectionObserver((e) => e[0].isIntersecting && kw.load(true), { rootMargin: '600px' });
		see.observe(el);
		return () => see.disconnect();
	}
	async function empty() {
		await kw.attempt(api.emptyTrash);
		kw.changed();
	}
	let sure = $state(false);
</script>

<svelte:window onkeydown={keys} />
<section class="list" aria-label={title}>
	<header>
		<div class="top">
			<h1>{title}</h1>
			{#if kw.target}
				<button class="icon phone" aria-label={t('Sync now')} disabled={kw.syncing} onclick={() => kw.sync(true)}><RefreshCw size={18} strokeWidth={1.5} /></button>
			{/if}
		</div>
		<div class="search">
			<Search size={16} strokeWidth={1.5} />
			<input id="search" bind:this={box} bind:value={kw.query} oninput={typed} placeholder={t('Search')} aria-label={t('Search {title}', { title })} autocomplete="off" />
			{#if kw.query}<button class="icon" aria-label={t('Clear the search')} onclick={clear}><X size={16} strokeWidth={1.5} /></button>{/if}
		</div>
		{#if !trash}
			<div class="chips">
				<button aria-pressed={!kw.route.label} onclick={() => kw.go({ place: 'notes' }, true)}>{t('All')}</button>
				{#each kw.labels as l (l.id)}
					<button aria-pressed={kw.route.label === l.id} {@attach (el) => { if (kw.route.label === l.id) el.scrollIntoView({ inline: 'center', block: 'nearest' }); }} onclick={() => kw.go({ place: 'notes', label: l.id }, true)}><Leaf color={l.color} />{l.name}</button>
				{/each}
			</div>
		{/if}
	</header>

	<div class="rows">
		{#if kw.loaded && !kw.error && !trash && !kw.route.label && !kw.query}<div class="home"><Garden /></div>{/if}
		{#if kw.error}
			<div class="none"><p class="error">{kw.error}</p><button class="btn" onclick={() => kw.reload()}>{t('Try again')}</button></div>
		{:else if kw.loaded && !kw.rows.length}
			<div class={['none', { first: !kw.query && !trash && !here }]}>
				<Teacher mood={kw.query ? 'thinking' : trash ? 'sleepy' : 'happy'} size={96} />
				{#if kw.query}
					<p>{here ? t('No note has “{query}” in {label}', { query: kw.query, label: here.name }) : t('No note has “{query}”', { query: kw.query })}</p>
					{#if here}<button class="btn" onclick={() => { const q = kw.query; kw.go({ place: 'notes' }, true); kw.query = q; void kw.load(); }}>{t('Search all notes')}</button>{/if}
				{:else if trash}
					<p>{t('The trash is empty. Deleted notes stay here for 30 days.')}</p>
				{:else if here}
					<p>{here.description || t('Nothing in {label} yet.', { label: here.name })}</p>
					<button class="btn" onclick={() => kw.compose()}>{t('Write the first one')}</button>
				{:else}
					<p>{t('Write something down. You can give it a label now, later or never.')}</p>
					<p class="small quiet wide">{t('Ctrl N starts a note. Ctrl K searches.')}</p>
					<button class="btn" onclick={() => kw.compose()}>{t('Write a note')}</button>
				{/if}
			</div>
		{/if}
		{#each kw.rows as r (r.id)}
			{const l = $derived(kw.label(r.label_id))}
			{const first = $derived(r.excerpt.trimStart().split('\n')[0])}
			<div style:--c={l?.color ?? 'var(--control)'} class={['row', { on: kw.route.note === r.id, done: r.done && l?.checkable }]}>
				{#if l?.checkable && !trash}<Tick done={r.done} label={t('{title}: done', { title: r.title || first })} onchange={(d) => kw.tick(r.id, d)} />{/if}
				<button class="open" aria-current={kw.route.note === r.id} onclick={() => kw.open(r.id)}>
					<span class="title">{r.title || first}{#if r.pinned}<Pin size={14} strokeWidth={1.5} aria-label={t('Pinned')} />{/if}</span>
					{#if r.title && first}<span class="text">{r.excerpt.replace(/\s+/g, ' ')}</span>{/if}
					<span class="meta">
						{#if l && !here}<span class="label"><Leaf color={l.color} />{l.name}</span>{/if}
						{#if r.due}<span class={{ late: !r.done && r.due < kw.today }}>{dueWords(r.due, kw.today)}</span>{:else}<span>{ago(r.updated_at)}</span>{/if}
					</span>
				</button>
			</div>
		{/each}
		{#if kw.more}{#key kw.rows.length}<div {@attach bottom}></div>{/key}{/if}
	</div>
	{#if trash && kw.rows.length}
		<footer>
			{#if sure}
				<button class="btn bad" onclick={() => { sure = false; void empty(); }}>{t('Delete all for good')}</button><button class="btn" onclick={() => (sure = false)}>{t('Keep them')}</button>
			{:else}<button class="btn" onclick={() => (sure = true)}>{t('Empty trash')}</button>{/if}
		</footer>
	{/if}
	{#if !trash}<button class="new" aria-label={t('New note')} onclick={() => kw.compose()}><Plus size={24} strokeWidth={2} /></button>{/if}
</section>

<style>
	.list { position: relative; display: flex; flex-direction: column; min-height: 0; min-width: 0; background: var(--paper); border-right: 1px solid var(--line); }
	header { padding: 16px 16px 8px; display: grid; gap: 12px; }
	.top { display: flex; align-items: center; justify-content: space-between; min-height: 36px; }
	h1 { min-width: 0; overflow-wrap: break-word; }
	.search { display: flex; align-items: center; gap: 8px; height: 42px; padding-left: 14px; border-radius: 14px; background: var(--raised); color: var(--ink-2); }
	.search:focus-within { outline: 2px solid var(--leaf-ink); }
	.search input { flex: 1; min-width: 0; height: 100%; border: 0; background: none; outline: none; color: var(--ink); }
	.chips, .new, .phone { display: none; }
	.rows { flex: 1; min-height: 0; overflow-y: auto; padding: 4px 12px 16px; }
	.home { display: none; }
	/* Each note is a card in the color of its label. */
	.row { --face: color-mix(in srgb, var(--c) 11%, var(--paper)); display: flex; align-items: flex-start; gap: 12px; padding: 0 14px; margin-bottom: 9px; border-radius: 16px; content-visibility: auto; contain-intrinsic-size: auto 92px; background: var(--face); box-shadow: 0 3px 0 color-mix(in srgb, var(--c) 30%, var(--paper)); transition: background-color 140ms var(--ease), transform 90ms var(--ease), box-shadow 90ms var(--ease); }
	/* The petals of a fresh tick fly out of the card. */
	.row:has(:global(.fresh)) { content-visibility: visible; }
	.row:has(.open:active) { transform: translateY(3px); box-shadow: none; }
	.row :global(.tick) { margin-top: 10px; }
	.row:hover { background: color-mix(in srgb, var(--c) 17%, var(--paper)); }
	.row.on { background: color-mix(in srgb, var(--c) 24%, var(--paper)); outline: 2px solid var(--c); }
	.open { flex: 1; min-width: 0; display: grid; gap: 2px; padding: 11px 0; text-align: left; border-radius: 6px; }
	.title, .text { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.title { font: 500 16px/1.35 var(--display); }
	.title :global(svg) { margin-left: 6px; vertical-align: -2px; color: var(--ink-3); }
	.text { color: var(--ink-2); font-size: 14px; }
	.meta { display: flex; gap: 12px; font-size: 13px; color: var(--ink-2); }
	.label { display: inline-flex; align-items: center; gap: 6px; }
	.late { color: var(--bad); }
	.done .title { color: var(--ink-3); text-decoration: line-through; text-decoration-thickness: 1px; }
	.done .title, .done .text { opacity: 0.9; }
	.none { display: grid; justify-items: start; gap: 12px; padding: 24px 8px; color: var(--ink-2); }
	footer { display: flex; gap: 8px; padding: 12px 16px; border-top: 1px solid var(--line); }
	@media (max-width: 760px) {
		.list { border: 0; background: var(--bg); }
		.home { display: block; margin-bottom: 16px; }
		.none.first :global(svg) { display: none; }
		header { padding-top: calc(12px + var(--top)); }
		.search { height: 48px; background: var(--paper); }
		.search input { font-size: 16px; }
		.phone { display: inline-grid; }
		.wide { display: none; }
		.chips { display: flex; gap: 8px; overflow-x: auto; margin-inline: -16px; padding: 2px 16px; scrollbar-width: none; }
		.chips button { display: inline-flex; align-items: center; gap: 6px; flex: none; min-height: 42px; padding: 0 14px; border-radius: 21px; background: var(--paper); color: var(--ink-2); font-family: var(--display); }
		.chips button[aria-pressed='true'] { background: var(--leaf); color: var(--on-leaf); font-weight: 500; }
		.chips button[aria-pressed='true'] :global(.leaf) { background: var(--on-leaf) !important; }
		.rows { padding-inline: 16px; padding-bottom: 104px; }
		.title { font-size: 17px; }
		.open { padding: 14px 0; }
		.row :global(.tick) { margin-top: 14px; }
		.new { position: absolute; right: 16px; bottom: 16px; display: grid; place-items: center; width: 64px; height: 64px; border-radius: 8px 28px 8px 28px; background: var(--leaf); color: var(--on-leaf); box-shadow: 0 4px 0 #3f8a08, var(--shadow); transition: transform 90ms var(--ease), box-shadow 90ms var(--ease); }
		.new:active { transform: translateY(4px); box-shadow: 0 0 0 #3f8a08; }
	}
</style>
