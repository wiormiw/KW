<script lang="ts">
	import { ArrowDown, ArrowUp, Plus } from '@lucide/svelte';
	import { api, type Label } from './api';
	import { t, told } from './i18n.svelte';
	import { kw } from './kw.svelte';
	import Leaf from './Leaf.svelte';

	type Form = { id: string | null; name: string; description: string; words: string; color: string; checkable: boolean };
	const colors = [['Leaf', '#3f8f4f'], ['Petal', '#d9668a'], ['Pollen', '#b98a10'], ['Lake', '#2f8a8a'], ['Ember', '#d1572a'], ['Sky', '#3c7fc0'], ['Plum', '#8a5aa8'], ['Stone', '#6f7a72']];
	let form = $state<Form | null>(null);
	let error = $state('');
	let removing = $state(false);
	let moveTo = $state('');

	const edit = (l: Label) => { [form, error, removing, moveTo] = [{ id: l.id, name: l.name, description: l.description, words: l.words, color: l.color, checkable: l.checkable }, '', false, '']; };
	const add = () => { [form, error, removing] = [{ id: null, name: '', description: '', words: '', color: colors[kw.labels.length % colors.length][1], checkable: false }, '', false]; };
	/** The four that come with KW. The store refuses to delete them too. */
	const builtIn = (id: string) => id.startsWith('00000000-0000-7000-8000-');
	const focus = (el: HTMLInputElement) => el.focus();

	async function run(work: () => Promise<unknown>) {
		error = '';
		try {
			await work();
			form = null;
			kw.changed();
		} catch (e) {
			error = told(e);
		}
	}
	function move(i: number, by: number) {
		const ids = kw.labels.map((l) => l.id);
		[ids[i], ids[i + by]] = [ids[i + by], ids[i]];
		void run(() => api.orderLabels(ids));
	}
</script>

<div class="head"><h1>{t('Labels')}</h1><button class="btn main" onclick={add}><Plus size={18} strokeWidth={2} />{t('New label')}</button></div>

{#snippet editor(f: Form)}
	<form onsubmit={(e) => (e.preventDefault(), run(() => api.saveLabel(f)))}>
		<label>{t('Name')}<input class="field" bind:value={f.name} maxlength="40" {@attach focus} /></label>
		<label>{t('Description')}<textarea class="field" bind:value={f.description} maxlength="500" placeholder={t('What belongs here?')}></textarea></label>
		<label>{t('Other words')}<input class="field" bind:value={f.words} maxlength="300" placeholder={t('recipe, resep, things to cook')} autocapitalize="off" autocomplete="off" /><span class="small quiet hint">{t('Ask also understands these as {name}. Put commas between them', { name: f.name.trim() || t('this label') })}</span></label>
		<fieldset>
			<legend>{t('Color')}</legend>
			{#each colors as [name, c] (c)}
				<label class="swatch" title={t(name)}><input class="sr" type="radio" name="color" value={c} checked={f.color === c} onchange={() => (f.color = c)} /><span style:background={c}></span><span class="sr">{t(name)}</span></label>
			{/each}
			<label class="own">{t('Your own')}<input type="color" bind:value={f.color} /></label>
		</fieldset>
		<label class="check"><input type="checkbox" bind:checked={f.checkable} /><span>{t('Things to finish')}<span class="small quiet">{t('Notes get a flower to tick and a due date')}</span></span></label>
		{#if error}<p class="error">{error}</p>{/if}
		{#if removing}
			{const n = $derived(kw.count(f.id)?.total ?? 0)}
			<div class="remove">
				{#if n}<label>{t(n === 1 ? 'Its {n} note goes to' : 'Its {n} notes go to', { n })}<select class="field" bind:value={moveTo}><option value="">{t('No label')}</option>{#each kw.labels.filter((l) => l.id !== f.id) as l (l.id)}<option value={l.id}>{l.name}</option>{/each}</select></label>{/if}
				<div class="row"><button type="button" class="btn bad" onclick={() => run(() => api.deleteLabel(f.id!, moveTo || null))}>{t('Delete {name}', { name: f.name })}</button><button type="button" class="btn" onclick={() => (removing = false)}>{t('Keep it')}</button></div>
			</div>
		{:else}
			<div class="row"><button class="btn main">{t('Save')}</button><button type="button" class="btn" onclick={() => (form = null)}>{t('Cancel')}</button>{#if f.id && !builtIn(f.id)}<button type="button" class="btn bad end" onclick={() => (removing = true)}>{t('Delete')}</button>{/if}</div>
		{/if}
	</form>
{/snippet}

{#if form && !form.id}{@render editor(form)}{/if}
{#if error && !form}<p class="error">{error}</p>{/if}
<ul>
	{#each kw.labels as l, i (l.id)}
		<li>
			{#if form?.id === l.id}{@render editor(form)}{:else}
				<div class="line">
					<button class="open" onclick={() => edit(l)}>
						<Leaf color={l.color} /><span class="words"><span class="name">{l.name}</span><span class="small quiet">{l.description || t('No description')}</span></span>
					</button>
					<button class="icon" aria-label={t('Move {name} up', { name: l.name })} disabled={i === 0} onclick={() => move(i, -1)}><ArrowUp size={18} strokeWidth={1.5} /></button>
					<button class="icon" aria-label={t('Move {name} down', { name: l.name })} disabled={i === kw.labels.length - 1} onclick={() => move(i, 1)}><ArrowDown size={18} strokeWidth={1.5} /></button>
				</div>
			{/if}
		</li>
	{/each}
</ul>

<style>
	.head { display: flex; align-items: center; justify-content: space-between; gap: 16px; }
	ul { list-style: none; margin-top: 16px; padding: 0; border-top: 1px solid var(--line); }
	li { border-bottom: 1px solid var(--line); }
	.line { display: flex; align-items: center; gap: 4px; padding: 6px 0; }
	.open { flex: 1; min-width: 0; display: flex; align-items: baseline; gap: 12px; padding: 8px; border-radius: 8px; text-align: left; }
	.open:hover { background: var(--bg); }
	.words { display: grid; gap: 2px; min-width: 0; overflow-wrap: anywhere; }
	.name { font-weight: 500; }
	form { display: grid; gap: 16px; padding: 20px 8px 24px; }
	form > label, .remove label { display: grid; gap: 6px; font-weight: 500; }
	.field, .hint { font-weight: 400; }
	fieldset { border: 0; margin: 0; padding: 0; display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
	legend { font-weight: 500; padding: 0 0 6px; }
	.swatch { padding: 4px; cursor: pointer; }
	.swatch > span:not(.sr) { display: block; width: 28px; height: 28px; border-radius: 0 14px 0 14px; }
	.swatch input:checked + span { outline: 2px solid var(--ink); outline-offset: 3px; }
	.swatch input:focus-visible + span { outline: 2px solid var(--leaf-ink); outline-offset: 3px; }
	.own { display: inline-flex; align-items: center; gap: 8px; color: var(--ink-2); margin-left: 8px; }
	.own input { width: 40px; height: 32px; padding: 0; border: 1px solid var(--control); border-radius: 6px; background: none; }
	form > .check { display: flex; align-items: flex-start; gap: 12px; }
	.check > span { display: grid; }
	.check .small { font-weight: 400; }
	input[type='checkbox'] { width: 18px; height: 18px; margin: 2px 0 0; accent-color: var(--leaf-ink); }
	.row { display: flex; flex-wrap: wrap; gap: 8px; }
	.end { margin-left: auto; }
	.remove { display: grid; gap: 12px; }
</style>
