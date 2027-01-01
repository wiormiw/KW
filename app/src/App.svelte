<script lang="ts">
	import { listen } from '@tauri-apps/api/event';
	import { getCurrentWindow } from '@tauri-apps/api/window';
	import { onMount, tick } from 'svelte';
	import { api } from './lib/api';
	import Ask from './lib/Ask.svelte';
	import Editor from './lib/Editor.svelte';
	import { kw } from './lib/kw.svelte';
	import Labels from './lib/Labels.svelte';
	import List from './lib/List.svelte';
	import Nav from './lib/Nav.svelte';
	import Settings from './lib/Settings.svelte';
	import { drawn } from './lib/theme';

	const split = $derived(kw.route.place === 'notes' || kw.route.place === 'trash');
	const jump = (to: string) => (to === 'new' ? kw.compose() : (kw.go({ place: 'notes' }), kw.open(to)));

	onMount(() => {
		void kw.start().then(tick).then(drawn);
		const w = getCurrentWindow();
		void w.show().catch(() => {});
		void listen('changed', () => (void kw.reload(), kw.refreshEditor()));
		void listen<string>('open', (e) => jump(e.payload));
		void api.startArgs().then(([a, b]) => (a === '--new' ? jump('new') : a === '--note' && b && jump(b))).catch(() => {});
		void w.onCloseRequested(async (e) => {
			if (await kw.flush()) return;
			e.preventDefault();
			kw.say('The open note is not saved. Copy its text before you close KW.', { bad: true, action: 'Close anyway', run: () => void w.destroy() });
		}).catch(() => {});
		// Android can stop an app in the background without a word.
		document.addEventListener('visibilitychange', () => (document.hidden ? void kw.flush() : kw.syncSoon(0)));
	});

	function keys(e: KeyboardEvent) {
		if (e.isComposing) return;
		const key = e.key.toLowerCase();
		if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey) {
			if (key === 'n') (e.preventDefault(), kw.compose());
			else if (key === 'k' || key === 'f') {
				e.preventDefault();
				if (!split) kw.go({ place: 'notes' });
				setTimeout(() => (document.getElementById('search') as HTMLInputElement | null)?.select());
			} else if (key === 's') (e.preventDefault(), void kw.flush());
		} else if (key === 'escape' && kw.route.note) kw.close();
	}
</script>

<svelte:window onkeydown={keys} />

<div class={['shell', { split, reading: !!kw.route.note }]}>
	<Nav />
	{#if split}
		<List />
		{#if kw.route.note}{#key kw.editor}<Editor />{/key}
		{:else}<div class="idle"><p class="quiet">Choose a note, or press Ctrl N to write one</p></div>{/if}
	{:else}
		<main class="page">
			{#if kw.route.place === 'ask'}<Ask />{:else if kw.route.place === 'labels'}<Labels />{:else}<Settings />{/if}
		</main>
	{/if}
</div>

<div class="toasts" aria-live="polite">
	{#if kw.toast}
		<div class={['toast', { bad: kw.toast.bad }]}>
			<span>{kw.toast.text}</span>
			{#if kw.toast.run}<button onclick={() => { const run = kw.toast?.run; kw.toast = null; run?.(); }}>{kw.toast.action}</button>{/if}
		</div>
	{/if}
</div>

<style>
	.shell { display: grid; grid-template-columns: 224px minmax(0, 1fr); grid-template-rows: minmax(0, 1fr); height: 100%; }
	.shell.split { grid-template-columns: 224px minmax(280px, 340px) minmax(0, 1fr); }
	.idle { display: grid; place-items: center; background: var(--paper); padding: 32px; text-align: center; }
	.toasts { position: fixed; inset: auto 0 calc(24px + var(--bottom)); display: grid; justify-items: center; pointer-events: none; padding: 0 16px; }
	.toast { display: flex; align-items: center; gap: 16px; max-width: 560px; min-height: 48px; padding: 12px 16px; border-radius: 12px; background: var(--ink); color: var(--paper); box-shadow: var(--shadow); pointer-events: auto; animation: rise 200ms var(--ease); }
	.toast button { font-weight: 600; text-decoration: underline; text-underline-offset: 3px; white-space: nowrap; position: relative; }
	.toast button::after { content: ''; position: absolute; inset: -14px; }
	.toast button:focus-visible { outline-color: currentColor; }
	@keyframes rise { from { opacity: 0; transform: translateY(8px); } }
	@media (max-width: 960px) { .shell.split { grid-template-columns: 200px 260px minmax(0, 1fr); } }
	@media (max-width: 760px) {
		.shell, .shell.split { grid-template: minmax(0, 1fr) auto / minmax(0, 1fr); }
		.shell > :global(.bar) { grid-row: 2; }
		.idle { display: none; }
		.shell.reading > :global(.list), .shell.reading > :global(.bar) { display: none; }
		.toasts { bottom: calc(80px + var(--bottom)); }
	}
</style>
