<script lang="ts">
	import { MessageCircleQuestionMark, NotebookText, Plus, RefreshCw, Settings, Tags, Trash2 } from '@lucide/svelte';
	import { kw, type Route } from './kw.svelte';
	import Leaf from './Leaf.svelte';

	const on = (r: Route) => (kw.route.place === r.place && (kw.route.label ?? '') === (r.label ?? '') ? 'page' : undefined);
	const places = [
		{ place: 'ask', text: 'Ask', Icon: MessageCircleQuestionMark },
		{ place: 'labels', text: 'Labels', Icon: Tags },
		{ place: 'trash', text: 'Trash', Icon: Trash2 },
		{ place: 'settings', text: 'Settings', Icon: Settings }
	] as const;
</script>

<nav class="side" aria-label="KW">
	<div class="head">
		<span class="name">KW</span>
		{#if kw.target}
			<button class="icon" aria-label="Sync now" title={kw.syncError || 'Sync now'} disabled={kw.syncing} onclick={() => kw.sync(true)}><RefreshCw size={18} strokeWidth={1.5} /></button>
		{/if}
	</div>
	<button class="btn main" onclick={() => kw.compose()}><Plus size={18} strokeWidth={2} />New note</button>
	<div class="group">
		<button class="item" aria-current={on({ place: 'notes' })} onclick={() => kw.go({ place: 'notes' })}>
			<span class="mark"><NotebookText size={16} strokeWidth={1.5} /></span><span class="text">All notes</span><span class="n">{kw.total || ''}</span>
		</button>
		{#each kw.labels as l (l.id)}
			{const c = $derived(kw.count(l.id))}
			<button class="item" title={l.description} aria-current={on({ place: 'notes', label: l.id })} onclick={() => kw.go({ place: 'notes', label: l.id })}>
				<span class="mark"><Leaf color={l.color} /></span><span class="text">{l.name}</span>
				<span class="n">{(l.checkable ? c?.open : c?.total) || ''}</span>
			</button>
		{/each}
		{#if kw.count(null)?.total}
			<button class="item" aria-current={on({ place: 'notes', label: 'none' })} onclick={() => kw.go({ place: 'notes', label: 'none' })}>
				<span class="mark"><Leaf /></span><span class="text">No label</span><span class="n">{kw.count(null)?.total}</span>
			</button>
		{/if}
	</div>
	<div class="group last">
		{#each places as { place, text, Icon } (place)}
			<button class="item" aria-current={on({ place })} onclick={() => kw.go({ place })}><span class="mark"><Icon size={16} strokeWidth={1.5} /></span><span class="text">{text}</span></button>
		{/each}
	</div>
</nav>

<nav class="bar" aria-label="KW">
	<button aria-current={kw.route.place === 'notes' ? 'page' : undefined} onclick={() => kw.go({ place: 'notes' })}><NotebookText size={20} strokeWidth={1.5} />Notes</button>
	{#each places as { place, text, Icon } (place)}
		<button aria-current={on({ place })} onclick={() => kw.go({ place })}><Icon size={20} strokeWidth={1.5} />{text}</button>
	{/each}
</nav>

<style>
	.side { display: flex; flex-direction: column; gap: 16px; padding: 16px 12px; background: var(--bg); border-right: 1px solid var(--line); overflow-y: auto; min-height: 0; }
	.head { display: flex; align-items: center; justify-content: space-between; min-height: 36px; padding-left: 8px; }
	.name { font-size: 18px; font-weight: 600; }
	.group { display: grid; gap: 2px; }
	.last { margin-top: auto; }
	.item { display: flex; align-items: center; gap: 8px; min-height: 34px; padding: 0 8px; border-radius: 8px; text-align: left; color: var(--ink-2); transition: background-color 140ms var(--ease); }
	.item:hover { background: var(--raised); color: var(--ink); }
	.item[aria-current] { background: var(--leaf-wash); color: var(--ink); font-weight: 500; }
	.mark { display: grid; place-items: center; width: 20px; flex: none; }
	.text { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.n { font-size: 13px; color: var(--ink-3); font-variant-numeric: tabular-nums; }
	.bar { display: none; }
	@media (max-width: 760px) {
		.side { display: none; }
		.bar { display: grid; grid-auto-flow: column; grid-auto-columns: 1fr; background: var(--bg); border-top: 1px solid var(--line); padding: 4px 4px calc(4px + var(--bottom)); }
		.bar button { display: grid; justify-items: center; gap: 2px; padding: 6px 0; font-size: 12px; line-height: 16px; border-radius: 8px; color: var(--ink-2); }
		.bar button[aria-current] { color: var(--leaf-ink); font-weight: 600; }
	}
</style>
