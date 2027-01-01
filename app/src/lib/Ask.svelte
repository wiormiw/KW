<script lang="ts" module>
	import type { Answer } from './api';
	// Kept while the user opens one of the notes and comes back.
	let kept = $state<{ question: string; asked: string; answer: Answer | null; text: string; used: number; note: boolean }>({ question: '', asked: '', answer: null, text: '', used: 0, note: false });
</script>

<script lang="ts">
	import { PenLine } from '@lucide/svelte';
	import { onDestroy, onMount } from 'svelte';
	import { api } from './api';
	import { t, told } from './i18n.svelte';
	import { kw } from './kw.svelte';
	import Leaf from './Leaf.svelte';
	import Teacher from './Teacher.svelte';
	import { ago, answerLine, dueWords } from './words';

	let busy = $state(false);
	let writing = $state(false);
	let error = $state('');
	let box: HTMLInputElement;
	const year = Number(kw.today.slice(0, 4));
	/** The answer stopped because the user wanted it, so it must not be saved by itself. */
	let stopped = false;
	const wishes = [t('A recipe for a Japanese omelette'), t('A plan to save 10 million rupiah by the end of {year}', { year: new Date().getFullYear() }), t('A packing list for three days in the mountains')];
	const examples = [t('What are my tasks for {year}?', { year }), t('What is overdue?'), t('Goals next year'), 'Tugas minggu ini'];

	onMount(() => { if (!kw.phone) box.focus(); });
	onDestroy(() => { if (writing) stop(); });
	function stop() {
		stopped = true;
		writing = false;
		void api.stopAnswer();
	}

	async function ask(question = kept.question) {
		if (!question.trim() || busy) return;
		[busy, error] = [true, ''];
		try {
			kept = { question, asked: question, answer: await api.ask(question, kw.today), text: '', used: 0, note: false };
		} catch (e) {
			error = told(e);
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
			if (mine === kept) error = told(e);
		}
		if (mine === kept) writing = false;
	}
	/** Something new, not from the notes. */
	async function compose(request = kept.question) {
		request = request.trim();
		if (!request || busy || writing) return;
		kept = { question: request, asked: request, answer: null, text: '', used: 0, note: true };
		const mine = kept;
		error = '';
		if (!kw.provider) return;
		[writing, stopped] = [true, false];
		try {
			const whole = await api.write(request, kw.today, (t) => { if (mine === kept) mine.text += t; });
			if (stopped || mine !== kept) return;
			if (whole) await keep();
			else error = t('The provider stopped before the end. Save what is there, or write it again.');
		} catch (e) {
			if (mine === kept) error = told(e);
		}
		if (mine === kept) writing = false;
	}
	async function keep() {
		const model = kw.provider?.model ?? 'AI';
		const { toDraft } = await import('./rich');
		const d = toDraft(kept.text, kw.labels);
		if (!d.title && !d.rich && !d.body.trim()) return (error = t('The answer was empty. Write it again, or try another model.'));
		const n = await kw.attempt(() => api.create({ ...d, title: d.title || kept.asked.slice(0, 80), done: false, pinned: false }));
		if (!n) return;
		kept = { question: '', asked: '', answer: null, text: '', used: 0, note: false };
		kw.changed();
		kw.go({ place: 'notes' });
		kw.open(n.id);
		kw.say(t('Written by {model}. Check the facts that matter', { model }), { action: t('Undo'), run: () => void kw.trash(n.id) });
	}
	const host = (url: string) => { try { return new URL(url).hostname; } catch { return url; } };
</script>

<div class="hello">
	<Teacher mood={writing || busy ? 'thinking' : 'happy'} size={92} />
	<h1>{writing && kept.note ? t('Give me a moment') : writing ? t('Reading your notes') : t('What do you need?')}</h1>
</div>
<form onsubmit={(e) => (e.preventDefault(), ask())}>
	<input class="field" bind:this={box} bind:value={kept.question} aria-label={t('Question or wish')} placeholder={t('What are my tasks for {year}?', { year })} enterkeyhint="search" autocomplete="off" />
	<button class="btn main" disabled={busy || writing || !kept.question.trim()}>{t('Ask my notes')}</button>
	<button type="button" class="btn" disabled={busy || writing || !kept.question.trim()} onclick={() => compose()}><PenLine size={16} strokeWidth={2} />{t('Write a note')}</button>
</form>

{#if error}<p class="error">{error}</p>{/if}

{#if kept.note}
	<div class="answer">
		{#if !kw.provider}
			<p>{t('To write something new, KW needs an AI provider. A local one like Ollama is free, and Claude, Gemini and others work with a key.')}</p>
			<div class="row"><button class="btn main" onclick={() => kw.go({ place: 'settings' })}>{t('Add a provider in Settings')}</button></div>
		{:else}
			{#if kept.text || writing}<div class="written" aria-busy={writing}>{kept.text || t('Thinking about it')}</div>{/if}
			<div class="row">
				{#if writing}<button class="btn" onclick={stop}>{t('Stop')}</button>
				{:else}
					{#if kept.text}<button class="btn main" onclick={keep}>{t('Save as a note')}</button>{/if}
					<button class="btn" onclick={() => compose(kept.asked)}>{t('Write it again')}</button>
				{/if}
				<span class="small quiet">{t('Sends your request and your labels with their descriptions to {host}, and no notes', { host: host(kw.provider.url) })}</span>
			</div>
		{/if}
	</div>
{:else if kept.answer}
	{const a = $derived(kept.answer)}
	<div class="answer">
		<h2 aria-live="polite">{answerLine({ ...a, count: a.notes.length })}</h2>
		{#if a.found === 'nothing'}
			<p class="quiet">{t('Try other words, a label name, or a time like “next week” or “{year}”.', { year })}</p>
		{:else}
			{#if kw.provider}
				{#if kept.text || writing}
					<div class="written" aria-live="polite" aria-busy={writing}>{kept.text || t('Reading your notes')}</div>
				{/if}
				<div class="row">
					{#if writing}<button class="btn" onclick={stop}>{t('Stop')}</button>
					{:else}<button class="btn" onclick={write}>{kept.text ? t('Write it again') : t('Summarize with {model}', { model: kw.provider.model })}</button>{/if}
					<span class="small quiet">{kept.used && kept.used < a.notes.length ? t('Only the first {n} notes fit into the question', { n: kept.used }) : t('Sends these notes to {host}', { host: host(kw.provider.url) })}</span>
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
									{#if n.done && l?.checkable}<span>{t('Done')}</span>{:else if n.due}<span class={{ error: n.due < kw.today }}>{dueWords(n.due, kw.today)}</span>{:else}<span>{ago(n.updated_at)}</span>{/if}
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
		<h2>{t('Find it in my notes')}</h2>
		<p class="quiet">{t('Works on this device, without AI. It knows your labels, dates, and English or Indonesian words for time.')}</p>
		<div class="examples">{#each examples as x (x)}<button class="btn" onclick={() => ask(x)}>{x}</button>{/each}</div>
	</div>
	<div class="answer">
		<h2>{t('Write something new')}</h2>
		<p class="quiet">{t('A recipe, a plan, a list. Your AI provider writes it, and it becomes a note that you can change.')}</p>
		<div class="examples">{#each wishes as x (x)}<button class="btn" onclick={() => compose(x)}>{x}</button>{/each}</div>
	</div>
{/if}

<style>
	.hello { display: flex; align-items: center; gap: 16px; }
	form { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 16px; }
	form .field { flex: 1 1 100%; }
	.examples .btn { white-space: normal; text-align: left; }
	.field { min-height: 44px; font-size: 16px; }
	form .btn { min-height: 44px; }
	form ~ .error { margin-top: 16px; }
	.answer { margin-top: 32px; display: grid; gap: 16px; }
	.examples, .row { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 12px; }
	.written { white-space: pre-wrap; overflow-wrap: anywhere; line-height: 1.65; padding: 16px; border-radius: 18px; background: var(--leaf-wash); }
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
