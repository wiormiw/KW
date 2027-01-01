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
	@keyframes bloom { from { opacity: 0; transform: scale(0.2) rotate(-60deg); } }
</style>
