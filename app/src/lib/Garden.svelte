<script lang="ts">
	import { locale, t } from './i18n.svelte';
	import { kw } from './kw.svelte';
	import Teacher from './Teacher.svelte';
	import { cheer } from './words';

	let { big = false }: { big?: boolean } = $props();
	const open = $derived(kw.counts.reduce((n, c) => n + c.open, 0));
	const says = $derived(cheer({ ...kw.garden, open, today: kw.today, hour: new Date().getHours() }));
	const letter = (d: string) => new Intl.DateTimeFormat(locale(), { weekday: 'short', timeZone: 'UTC' }).format(new Date(`${d}T00:00:00Z`));
	const words = (d: { flowers: number; wrote: boolean }) => (d.flowers ? t('{n} finished', { n: d.flowers }) : d.wrote ? t('you wrote something') : t('nothing yet'));
</script>

<section class={['garden', { big }]} aria-label={t('Your week')}>
	<div class="talk">
		{#key says.mood}<Teacher mood={says.mood} size={big ? 148 : 84} />{/key}
		<p class="bubble">{says.text}</p>
	</div>
	<ol>
		{#each kw.garden.week as d, i (d.day)}
			<li class={{ today: d.day === kw.today }} style:--i={i}>
				<span class="sr">{letter(d.day)}: {words(d)}</span>
				<svg viewBox="0 0 40 64" aria-hidden="true">
					{#if d.flowers}
						<g class="plant">
							<path class="stem" d="M20 60V26" /><path class="leaf" d="M20 50q-12 0-13-11 12 0 13 11ZM20 44q12 0 13-11-12 0-13 11Z" />
							<!-- More than three would not fit into the row. -->
							{#each [[20, 18, 1], [9, 30, 0.62], [31, 26, 0.62]].slice(0, d.flowers) as [x, y, s] (x)}
								<g transform="translate({x} {y}) scale({s})"><g class="petal">{#each [0, 72, 144, 216, 288] as a (a)}<ellipse cy="-7" rx="4.6" ry="6.4" transform="rotate({a})" />{/each}</g><circle class="pollen" r="3.8" /></g>
							{/each}
						</g>
					{:else if d.wrote}
						<g class="plant"><path class="stem" d="M20 60V44" /><path class="leaf" d="M20 47q-12 0-13-11 12 0 13 11ZM20 45q12 0 13-11-12 0-13 11Z" /></g>
					{/if}
					<ellipse class="soil" cx="20" cy="60" rx="13" ry="3.5" />
				</svg>
				<span class="day" aria-hidden="true">{letter(d.day)}</span>
			</li>
		{/each}
	</ol>
	<p class="sum"><strong>{kw.garden.streak}</strong> {kw.garden.streak === 1 ? t('day in a row') : t('days in a row')}<strong>{kw.garden.total}</strong> {kw.garden.total === 1 ? t('flower so far') : t('flowers so far')}</p>
</section>

<style>
	.garden { display: grid; gap: 12px; padding: 16px; border-radius: 24px; background: var(--leaf-wash); }
	.talk { display: flex; align-items: flex-end; gap: 14px; }
	.bubble { position: relative; flex: 1; min-width: 0; align-self: center; padding: 12px 16px; border-radius: 18px; background: var(--paper); font: 500 16px/1.35 var(--display); text-wrap: balance; }
	.bubble::before { content: ''; position: absolute; left: -7px; bottom: 18px; width: 16px; height: 16px; border-radius: 0 0 0 5px; background: inherit; transform: rotate(45deg); }
	ol { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); }
	li { display: grid; justify-items: center; gap: 2px; border-radius: 14px; padding: 4px 0; }
	li svg { width: 100%; max-width: 44px; overflow: visible; }
	.today { background: color-mix(in srgb, var(--leaf) 26%, transparent); }
	.day { font-size: 12px; color: var(--ink-2); }
	.today .day { color: var(--ink); font-weight: 600; }
	.plant { transform-origin: 20px 60px; animation: grow 500ms var(--ease) backwards; animation-delay: calc(var(--i) * 50ms); }
	.stem { fill: none; stroke: var(--leaf-deep); stroke-width: 3; stroke-linecap: round; }
	.leaf { fill: var(--leaf); }
	.petal { fill: var(--petal); }
	.pollen { fill: var(--pollen); }
	.soil { fill: color-mix(in srgb, #7a4a26 62%, var(--leaf-wash)); }
	.sum { font-size: 14px; color: var(--ink-2); text-align: center; }
	.sum strong { font: 600 18px/1 var(--display); color: var(--ink); }
	.sum strong + :global(*), .sum strong:last-of-type { margin-left: 20px; }
	@keyframes grow { from { transform: scale(0.2, 0); } }
	.big { width: min(440px, 100%); padding: 24px; gap: 20px; border-radius: 32px; }
	.big .bubble { font-size: 20px; }
</style>
