<script lang="ts" module>
	import type { Answer } from './api';
	// Kept while the user opens one of the notes and comes back.
	let kept = $state<{ question: string; asked: string; answer: Answer | null; text: string; used: number }>({ question: '', asked: '', answer: null, text: '', used: 0 });
</script>

<script lang="ts">
	import { onDestroy, onMount } from 'svelte';
	import { api } from './api';
	import { kw } from './kw.svelte';
	import Leaf from './Leaf.svelte';
	import { ago, answerLine, dueWords } from './words';

	let busy = $state(false);
	let writing = $state(false);
	let error = $state('');
	let box: HTMLInputElement;
	const year = Number(kw.today.slice(0, 4));
	const examples = [`What are my tasks for ${year}?`, 'What is overdue?', 'Goals next year', 'Tugas minggu ini'];

	onMount(() => { if (!kw.phone) box.focus(); });
	onDestroy(() => { if (writing) void api.stopAnswer(); });

	async function ask(question = kept.question) {
		if (!question.trim() || busy) return;
		[busy, error] = [true, ''];
		try {
			kept = { question, asked: question, answer: await api.ask(question, kw.today), text: '', used: 0 };
		} catch (e) {
			error = String(e);
		}
		[busy, writing] = [false, false];
	}

	async function write() {
		const mine = kept;
		[writing, error] = [true, ''];
		kept.text = '';
		kept.used = 0;
		try {
			const used = await api.askProvider(kept.asked, kw.today, (t) => { if (mine === kept) kept.text += t; });
			if (mine === kept) kept.used = used;
		} catch (e) {
			if (mine === kept) error = String(e);
		}
		if (mine === kept) writing = false;
	}
	const host = (url: string) => { try { return new URL(url).hostname; } catch { return url; } };
</script>

<h1>Ask your notes</h1>
<form onsubmit={(e) => (e.preventDefault(), ask())}>
	<input class="field" bind:this={box} bind:value={kept.question} aria-label="Question" placeholder="What are my tasks for {year}?" enterkeyhint="search" autocomplete="off" />
	<button class="btn main" disabled={busy || !kept.question.trim()}>Ask</button>
</form>

{#if error}<p class="error">{error}</p>{/if}

{#if kept.answer}
	{const a = $derived(kept.answer)}
	<div class="answer">
		<h2 aria-live="polite">{answerLine({ ...a, count: a.notes.length })}</h2>
		{#if a.found === 'nothing'}
			<p class="quiet">Try other words, a label name, or a time like “next week” or “{year}”.</p>
		{:else}
			{#if kw.provider}
				{#if kept.text || writing}
					<div class="written" aria-live="polite" aria-busy={writing}>{kept.text || 'Reading your notes'}</div>
				{/if}
				<div class="row">
					{#if writing}<button class="btn" onclick={() => { void api.stopAnswer(); writing = false; }}>Stop</button>
					{:else}<button class="btn" onclick={write}>{kept.text ? 'Write it again' : `Summarize with ${kw.provider.model}`}</button>{/if}
					<span class="small quiet">{kept.used && kept.used < a.notes.length ? `Only the first ${kept.used} notes fit into the question` : `Sends these notes to ${host(kw.provider.url)}`}</span>
				</div>
			{/if}
			<ol>
				{#each a.notes as n, i (n.id)}
					{const l = $derived(kw.label(n.label_id))}
					<li>
						<button onclick={() => (kw.go({ place: 'notes' }), kw.open(n.id))}>
							<span class="n">{i + 1}</span>
							<span class="main-text">
								<span class={['title', { done: n.done && l?.checkable }]}>{n.title || n.body.trim().split('\n')[0]}</span>
								{#if n.title && n.body.trim()}<span class="text">{n.body.trim().slice(0, 280)}</span>{/if}
								<span class="meta">
									{#if l}<span class="label"><Leaf color={l.color} />{l.name}</span>{/if}
									{#if n.done && l?.checkable}<span>Done</span>{:else if n.due}<span class={{ error: n.due < kw.today }}>{dueWords(n.due, kw.today)}</span>{:else}<span>{ago(n.updated_at)}</span>{/if}
								</span>
							</span>
						</button>
					</li>
				{/each}
			</ol>
		{/if}
	</div>
{:else}
	<div class="answer">
		<p class="quiet">KW finds the notes that fit, on this device. It knows your labels, dates, and English or Indonesian words for time.</p>
		<div class="examples">{#each examples as x (x)}<button class="btn" onclick={() => ask(x)}>{x}</button>{/each}</div>
	</div>
{/if}

<style>
	form { display: flex; gap: 8px; margin-top: 16px; }
	.field { min-height: 44px; font-size: 16px; }
	form .btn { min-height: 44px; }
	form ~ .error { margin-top: 16px; }
	.answer { margin-top: 32px; display: grid; gap: 16px; }
	.examples, .row { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 12px; }
	.written { white-space: pre-wrap; overflow-wrap: anywhere; line-height: 1.65; padding: 16px; border-radius: 12px; background: var(--leaf-wash); }
	ol { list-style: none; margin: 0; padding: 0; border-top: 1px solid var(--line); }
	li { border-bottom: 1px solid var(--line); }
	li button { display: flex; gap: 12px; width: 100%; padding: 14px 8px; text-align: left; border-radius: 8px; transition: background-color 140ms var(--ease); }
	li button:hover { background: var(--bg); }
	.n { width: 20px; flex: none; color: var(--ink-3); font-variant-numeric: tabular-nums; }
	.main-text { display: grid; gap: 4px; min-width: 0; overflow-wrap: anywhere; }
	.title { font-weight: 500; }
	.title.done { color: var(--ink-3); text-decoration: line-through; }
	.text { color: var(--ink-2); font-size: 14px; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; white-space: pre-line; }
	.meta { display: flex; gap: 12px; font-size: 13px; color: var(--ink-3); }
	.label { display: inline-flex; align-items: center; gap: 6px; }
</style>
