<script lang="ts">
	import { api, type Choice, type Plan } from './api';
	import { t, told } from './i18n.svelte';
	import { kw } from './kw.svelte';

	let { plan, onclose }: { plan: Plan; onclose: () => void } = $props();
	let choices = $state<Record<string, Choice>>({});
	let restore = $state(false);
	let busy = $state(false);
	let error = $state('');

	const some = (n: number, one: string, many: string) => (n ? [t(n === 1 ? one : many, { n })] : []);
	const lines = $derived([
		...some(plan.new, '{n} new note', '{n} new notes'),
		...some(plan.updated, '{n} note is newer in the file', '{n} notes are newer in the file'),
		...some(plan.deleted, '{n} note moves to the trash', '{n} notes move to the trash'),
		...some(plan.older, '{n} note is newer here and stays', '{n} notes are newer here and stay'),
		...some(plan.unchanged, '{n} note is the same', '{n} notes are the same'),
		...plan.new_labels.map((l) => t('New label: {name}', { name: l }))
	]);
	const nothing = $derived(!plan.new && !plan.updated && !plan.deleted && !plan.conflicts.length && !plan.new_labels.length && !(restore && plan.in_trash));

	async function apply() {
		busy = true;
		error = '';
		await kw.flush();
		try {
			await api.applyExcel($state.snapshot(choices), restore);
			kw.changed();
			kw.refreshEditor();
			kw.say(t('Import finished'));
			onclose();
		} catch (e) {
			error = told(e);
		}
		busy = false;
	}
</script>

<div class="plan">
	<h3>{nothing ? t('Nothing to import') : t('This is what the import does')}</h3>
	<ul>{#each lines as l (l)}<li>{l}</li>{/each}</ul>
	{#if plan.in_trash}
		<label class="check"><input type="checkbox" bind:checked={restore} /><span>{t(plan.in_trash === 1 ? 'Bring back {n} note that you deleted here' : 'Bring back {n} notes that you deleted here', { n: plan.in_trash })}</span></label>
	{/if}
	{#if plan.problems.length}
		<div><p class="error">{t('Please look at this')}</p><ul>{#each plan.problems as p, i (i)}<li>{told(p)}</li>{/each}</ul></div>
	{/if}
	{#each plan.conflicts as c (c.id)}
		<fieldset>
			<legend>{t('{title} changed here and in the file', { title: c.title || t('Untitled') })}</legend>
			<div class="sides">
				{#each [['mine', t('Here'), c.mine_title, c.mine], ['theirs', t('In the file'), c.theirs_title, c.theirs]] as [v, name, title, text] (v)}
					<label><span><input type="radio" name={c.id} checked={choices[c.id] === v} onchange={() => (choices[c.id] = v as Choice)} />{name}</span><span class="text">{title}{'\n'}{text.slice(0, 600)}</span></label>
				{/each}
			</div>
			<label class="both"><input type="radio" name={c.id} checked={(choices[c.id] ?? 'both') === 'both'} onchange={() => (choices[c.id] = 'both')} />{t('Keep both, as two notes')}</label>
		</fieldset>
	{/each}
	{#if error}<p class="error">{error}</p>{/if}
	<div class="row">
		{#if nothing}<button class="btn" onclick={onclose}>{t('Close')}</button>
		{:else}<button class="btn main" disabled={busy} onclick={apply}>{busy ? t('Importing') : t('Import')}</button><button class="btn" disabled={busy} onclick={onclose}>{t('Cancel')}</button>{/if}
	</div>
</div>

<style>
	.plan { display: grid; gap: 16px; padding: 16px; border: 1px solid var(--line); border-radius: 12px; background: var(--bg); }
	h3 { font-size: 15px; font-weight: 600; }
	ul { margin: 0; padding-left: 20px; display: grid; gap: 4px; }
	fieldset { border: 0; margin: 0; padding: 16px 0 0; border-top: 1px solid var(--line); display: grid; gap: 12px; min-width: 0; }
	legend { float: left; font-weight: 500; padding: 0; overflow-wrap: anywhere; }
	.sides { display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 12px; }
	.sides label { display: grid; gap: 8px; align-content: start; min-width: 0; }
	.text { white-space: pre-wrap; overflow-wrap: anywhere; max-height: 180px; overflow-y: auto; padding: 12px; border-radius: 8px; background: var(--paper); font-size: 14px; }
	input { accent-color: var(--leaf-ink); margin: 0 8px 0 0; width: 16px; height: 16px; vertical-align: -3px; }
	.check { display: flex; align-items: center; }
	.row { display: flex; gap: 8px; }
</style>
