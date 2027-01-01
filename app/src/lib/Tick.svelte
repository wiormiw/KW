<script lang="ts">
	let { done, label, onchange }: { done: boolean; label: string; onchange: (done: boolean) => void } = $props();
	// Only a tick by hand blooms. A list that loads does not.
	let fresh = $state(false);
</script>

<button class={['tick', { done, fresh }]} role="checkbox" aria-checked={done} aria-label={label} onclick={() => { fresh = true; onchange(!done); }}>
	<svg viewBox="-12 -12 24 24" width="24" height="24" aria-hidden="true">
		<circle class="bud" r="8.25" />
		<g class="flower">
			{#each [0, 72, 144, 216, 288] as turn (turn)}<ellipse cy="-6" rx="3.9" ry="5.2" transform="rotate({turn})" />{/each}
			<circle class="pollen" r="3.1" />
		</g>
		{#if fresh && done}<g class="burst" aria-hidden="true">{#each [20, 65, 110, 155, 200, 245, 290, 335] as a, i (a)}<g transform="rotate({a})"><ellipse class="fly" rx="1.7" ry="3" style:--far="{i % 2 ? -26 : -20}px" /></g>{/each}</g>{/if}
	</svg>
</button>

<style>
	.tick { position: relative; display: grid; place-items: center; width: 24px; height: 24px; border-radius: 50%; flex: none; }
	.tick::after { content: ''; position: absolute; inset: -10px; }
	.bud { fill: transparent; stroke: var(--control); stroke-width: 1.5; transition: stroke 140ms var(--ease); }
	.tick:hover .bud { stroke: var(--petal); }
	.done .bud { opacity: 0; }
	.flower { fill: var(--petal); opacity: 0; }
	.done .flower { opacity: 1; }
	.pollen { fill: var(--pollen); }
	.fresh.done .flower { animation: bloom 360ms var(--ease); }
	svg { overflow: visible; }
	.burst { pointer-events: none; }
	.fly { fill: var(--petal); opacity: 0; animation: fly 620ms var(--ease); }
	g:nth-child(even) > .fly { fill: var(--leaf); }
	@keyframes fly { from { opacity: 1; transform: translateY(-6px); } to { opacity: 0; transform: translateY(var(--far)) rotate(80deg); } }
	@keyframes bloom { from { opacity: 0; transform: scale(0.2) rotate(-60deg); } }
</style>
