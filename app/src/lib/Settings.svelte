<script lang="ts">
	import { onMount } from 'svelte';
	import { api, type Plan } from './api';
	import Import from './Import.svelte';
	import { kw } from './kw.svelte';
	import Leaf from './Leaf.svelte';
	import { applyTheme, theme, type Theme } from './theme';
	import { ago, localDay } from './words';

	// ---- theme
	let look = $state<Theme>(theme());
	const looks: [Theme, string][] = [['system', 'System'], ['light', 'Light'], ['dark', 'Dark']];

	// ---- Excel
	let plan = $state<Plan | null>(null);
	let choosing = $state(false);
	let chosen = $state<string[]>([]);
	let working = $state('');
	async function exportAll(labels: string[] | null) {
		working = 'export';
		await kw.flush();
		if (await kw.attempt(() => api.exportExcel(labels, localDay()))) {
			kw.say('Excel file saved');
			choosing = false;
		}
		working = '';
	}
	async function readFile() {
		working = 'import';
		plan = (await kw.attempt(api.readExcel)) ?? null;
		working = '';
	}

	// ---- sync
	let code = $state<{ link: string; svg: string; address: string } | null>(null);
	let pasted = $state('');
	let pasting = $state(false);
	let syncError = $state('');
	let known = 0;
	$effect(() => {
		// The phone used the code, so it is not needed any more.
		if (code && kw.peers.length > known) {
			code = null;
			kw.say(`${kw.peers.at(-1)?.name} is connected`);
		}
	});
	async function show() {
		syncError = '';
		known = kw.peers.length;
		try { code = await api.invite(); } catch (e) { syncError = String(e); }
	}
	async function pair(link: string) {
		syncError = '';
		try {
			await api.pair(link);
			[pasted, pasting] = ['', false];
			await kw.reload();
			await kw.sync(true);
			syncError = kw.syncError;
		} catch (e) { syncError = String(e); }
	}
	async function scan() {
		syncError = '';
		try {
			const s = await import('@tauri-apps/plugin-barcode-scanner');
			let p = await s.checkPermissions();
			if (p !== 'granted') p = await s.requestPermissions();
			if (p !== 'granted') { [syncError, pasting] = ['KW may not use the camera. Allow it in the Android settings, or paste the code.', true]; return; }
			document.documentElement.dataset.scan = '';
			// Back closes the camera, like a screen of its own.
			history.pushState(null, '');
			const closed = new Promise<null>((done) => addEventListener('popstate', () => done(null), { once: true }));
			const found = await Promise.race([closed, s.scan({ windowed: true, formats: [s.Format.QRCode] })]);
			if (found) history.back();
			else await s.cancel();
			delete document.documentElement.dataset.scan;
			if (found) await pair(found.content);
		} catch (e) {
			if ('scan' in document.documentElement.dataset) history.back();
			delete document.documentElement.dataset.scan;
			syncError = String(e);
		}
	}
	async function copy() {
		await navigator.clipboard.writeText(code!.link).then(() => kw.say('Code copied'), () => kw.say('The code could not be copied', { bad: true }));
	}
	async function forget(id: string) {
		await kw.attempt(() => api.forget(id));
		await kw.reload();
	}

	// ---- AI
	const presets = [
		{ name: 'Claude', url: 'https://api.anthropic.com/v1', model: 'claude-opus-5-6' },
		{ name: 'Ollama', url: 'http://localhost:11434/v1' },
		{ name: 'OpenRouter', url: 'https://openrouter.ai/api/v1' },
		{ name: 'Gemini', url: 'https://generativelanguage.googleapis.com/v1beta/openai' },
		{ name: 'Groq', url: 'https://api.groq.com/openai/v1' }
	];
	let url = $state('');
	let model = $state('');
	let key = $state('');
	let hasKey = $state(false);
	let aiError = $state('');
	let session = $state(false);
	onMount(async () => {
		[url, model] = [kw.provider?.url ?? '', kw.provider?.model ?? ''];
		hasKey = await api.hasKey().catch(() => false);
	});
	async function saveAi(remove = false) {
		aiError = '';
		if (remove) [url, model, key] = ['', '', ''];
		try {
			const kept = await api.saveProvider(url, model, key || null);
			session = !kept && !!key;
			key = '';
			hasKey = await api.hasKey();
			await kw.reload();
			kw.say(remove ? 'AI provider removed' : 'AI provider saved');
		} catch (e) { aiError = String(e); }
	}
</script>

<div class="scan"><p>Point the camera at the code on your PC</p><button class="btn" onclick={() => history.back()}>Cancel</button></div>

<h1>Settings</h1>

<section>
	<h2 id="look">Appearance</h2>
	<div class="looks" role="radiogroup" aria-labelledby="look">
		{#each looks as [v, name] (v)}<label><input class="sr" type="radio" name="look" value={v} bind:group={look} onchange={() => applyTheme(look)} /><span>{name}</span></label>{/each}
	</div>
</section>

<section>
	<h2>Excel</h2>
	<p class="quiet">One sheet for each label. Change the file in Excel or LibreOffice, or take it to another device, then import it. KW shows you what changes first, and makes a backup.</p>
	{#if plan}<Import {plan} onclose={() => (plan = null)} />{:else}
		<div class="row">
			<button class="btn" disabled={!!working} onclick={() => exportAll(null)}>Export all notes</button>
			<button class="btn" disabled={!!working} aria-expanded={choosing} onclick={() => (choosing = !choosing)}>Export some labels</button>
			<button class="btn" disabled={!!working} onclick={readFile}>{working === 'import' ? 'Reading the file' : 'Import a file'}</button>
		</div>
		{#if choosing}
			<div class="choose">
				{#each kw.labels as l (l.id)}<label><input type="checkbox" value={l.id} bind:group={chosen} /><Leaf color={l.color} />{l.name}</label>{/each}
				<button class="btn main" disabled={!chosen.length || !!working} onclick={() => exportAll($state.snapshot(chosen))}>Export</button>
			</div>
		{/if}
	{/if}
</section>

<section>
	<h2>Sync over Wi-Fi</h2>
	{#each kw.peers as p (p.id)}
		<div class="peer">
			<span class="grow"><strong>{p.name}</strong><span class="small quiet">{p.last_sync ? `Last sync ${ago(p.last_sync)}` : 'Not synced yet'}</span></span>
			{#if p.target}<button class="btn" disabled={kw.syncing} onclick={() => kw.sync(true)}>{kw.syncing ? 'Syncing' : 'Sync now'}</button>{/if}
			<button class="btn bad" onclick={() => forget(p.id)}>Remove</button>
		</div>
	{/each}
	{#if kw.phone}
		{#if !kw.target}
			<p class="quiet">On your PC, open KW, go to Settings and choose “Connect a phone”. Then scan the code. Both devices must be in the same Wi-Fi.</p>
			<div class="row"><button class="btn main" onclick={scan}>Scan the code</button><button class="btn" onclick={() => (pasting = !pasting)}>Paste the code</button></div>
		{:else}<p class="quiet small">KW syncs when you open it and after you write. The notes stay in your own network.</p>{/if}
	{:else if code}
		<div class="code">
			<div class="qr" role="img" aria-label="Pairing code">{@html code.svg}</div>
			<div class="steps">
				<p>In KW on your phone, open Settings and choose “Scan the code”. It works for 10 minutes.</p>
				<p class="small quiet">If the phone finds nothing, the firewall of this PC may block it. This lets your home network in:</p>
				<code>sudo ufw allow from {code.address.split('.').slice(0, 3).join('.')}.0/24 to any port {code.address.split(':')[1]}</code>
				<div class="row"><button class="btn" onclick={copy}>Copy the code</button><button class="btn" onclick={() => (code = null)}>Close</button></div>
			</div>
		</div>
	{:else}
		{#if !kw.peers.length}<p class="quiet">Your phone and this PC exchange notes directly, encrypted, without a cloud.</p>{/if}
		<div class="row"><button class="btn" onclick={show}>Connect a phone</button><button class="btn" onclick={() => (pasting = !pasting)}>Paste a code from another PC</button></div>
	{/if}
	{#if pasting}
		<form class="line" onsubmit={(e) => (e.preventDefault(), pair(pasted))}><input class="field" bind:value={pasted} placeholder="kw://pair" aria-label="Pairing code" autocomplete="off" /><button class="btn main" disabled={!pasted.trim()}>Connect</button></form>
	{/if}
	{#if syncError}<p class="error">{syncError}</p>{/if}
</section>

<section>
	<h2>AI provider</h2>
	<p class="quiet">Optional. Ask already finds your notes without it. With a provider, it can also sum up what it found, or write a new note for you. Things go there only when you press a button, and each button says what it sends.</p>
	<form onsubmit={(e) => (e.preventDefault(), saveAi())}>
		<div class="row">{#each presets as p (p.name)}<button type="button" class="btn" aria-pressed={url === p.url} onclick={() => { url = p.url; if (p.model) model = p.model; }}>{p.name}</button>{/each}</div>
		<label>Address<input class="field" type="url" bind:value={url} placeholder="https://example.com/v1" autocomplete="off" /></label>
		<label>Model<input class="field" bind:value={model} placeholder="The name that the provider uses" autocomplete="off" autocapitalize="off" /></label>
		<label>Key<input class="field" type="password" bind:value={key} placeholder={hasKey ? 'A key is saved. Write here to replace it' : 'Empty if it needs none, like Ollama'} autocomplete="off" /></label>
		{#if session}<p class="error small">{kw.phone ? 'Android did not accept the key' : 'KWallet is off or locked'}, so KW forgets the key when you close it.{kw.phone ? '' : ' Turn KWallet on in the System Settings and save again to keep it.'}</p>
		{:else}<p class="small quiet">The key goes into {kw.phone ? 'the Android Keystore' : 'KWallet'}, never into a file of KW.</p>{/if}
		{#if aiError}<p class="error">{aiError}</p>{/if}
		<div class="row"><button class="btn main" disabled={!url.trim()}>Save</button>{#if kw.provider}<button type="button" class="btn bad" onclick={() => saveAi(true)}>Remove</button>{/if}</div>
	</form>
</section>

<style>
	/* While the camera runs, the page is a window to it and only this shows. */
	.scan { display: none; }
	:global(html[data-scan]), :global(html[data-scan] *) { background: transparent !important; border-color: transparent !important; visibility: hidden; }
	:global(html[data-scan]) .scan { display: grid; position: fixed; inset: auto 16px calc(24px + var(--bottom)); z-index: 1; justify-items: center; gap: 16px; visibility: visible; }
	:global(html[data-scan]) .scan > * { visibility: visible; background: var(--paper) !important; padding: 12px 16px; border-radius: 12px; }
	section { display: grid; gap: 12px; padding: 28px 0; border-bottom: 1px solid var(--line); }
	section:last-of-type { border: 0; }
	h1 + section { padding-top: 24px; }
	.row, .line, .peer { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
	.line { flex-wrap: nowrap; }
	.looks { display: inline-flex; justify-self: start; padding: 4px; gap: 4px; border-radius: 12px; background: var(--raised); }
	.looks span { display: grid; place-items: center; min-height: 36px; padding: 0 20px; border-radius: 8px; cursor: pointer; color: var(--ink-2); }
	.looks input:checked + span { background: var(--paper); color: var(--ink); font-weight: 500; box-shadow: var(--shadow-small); }
	.looks input:focus-visible + span { outline: 2px solid var(--leaf-ink); }
	.choose { display: flex; flex-wrap: wrap; align-items: center; gap: 12px 20px; }
	.choose label { display: inline-flex; align-items: center; gap: 8px; min-height: 36px; }
	input[type='checkbox'] { width: 18px; height: 18px; margin: 0; accent-color: var(--leaf-ink); }
	.peer { padding: 4px 0; }
	.grow { flex: 1; display: grid; min-width: 140px; }
	strong { font-weight: 500; }
	.code { display: flex; flex-wrap: wrap; gap: 24px; }
	.qr { width: 240px; height: 240px; border-radius: 12px; overflow: hidden; background: white; /* cameras need it, in both themes */ flex: none; }
	.qr :global(svg) { display: block; width: 100%; height: 100%; }
	.steps { flex: 1 1 260px; min-width: 0; display: grid; gap: 12px; align-content: start; }
	code { padding: 8px 12px; border-radius: 8px; background: var(--raised); font-size: 13px; overflow-wrap: anywhere; user-select: all; }
	form { display: grid; gap: 16px; }
	form.line { display: flex; }
	form label { display: grid; gap: 6px; font-weight: 500; }
	.field { font-weight: 400; }
	[aria-pressed='true'] { background: var(--leaf-wash); }
</style>
