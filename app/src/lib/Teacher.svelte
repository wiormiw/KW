<script lang="ts" module>
	export type Mood = 'happy' | 'proud' | 'sleepy' | 'thinking';
</script>

<script lang="ts">
	/** The girl from the logo (design/icon.svg), here with a face that changes. */
	let { mood = 'happy', size = 120 }: { mood?: Mood; size?: number } = $props();
</script>

<svg class={mood} viewBox="120 90 784 934" width={size} height={size * 1.19} aria-hidden="true">
	<path d="M512 116C300 116 214 262 214 450c0 150-8 270-62 372 96 52 214 46 286 4h148c72 42 190 48 286-4-54-102-62-222-62-372 0-188-86-334-298-334Z" fill="#4f9c12" />
	<path d="M196 1024C196 880 318 812 512 812s316 68 316 212Z" fill="#2f7416" />
	<path d="M400 816 512 940 624 816 590 770H434Z" fill="#fff6d6" />
	<rect x="450" y="700" width="124" height="130" rx="58" fill="#eeb98a" />
	<path d="M512 876C474 836 428 824 406 834c-14 30-14 70 0 98 22 10 68-4 106-42 38 38 84 52 106 42 14-28 14-68 0-98-22-10-68 2-106 42Z" fill="#e76329" />
	<rect x="486" y="852" width="52" height="60" rx="20" fill="#b8430f" />
	<g class="head">
		<path d="M278 430C278 280 376 220 512 220s234 60 234 210v100c0 144-108 240-234 240S278 674 278 530Z" fill="#ffdcb4" />
		<g fill="#f4a08a" opacity={mood === 'proud' ? 1 : 0.7}><ellipse cx="346" cy="646" rx="40" ry="24" /><ellipse cx="678" cy="646" rx="40" ry="24" /></g>
		<path d="M512 130C316 130 232 262 232 440c0 96-2 190-24 270 60-22 96-100 96-212 0-56 8-96 26-126 90-8 176-48 232-116 30 66 84 108 146 120 10 32 12 72 12 122 0 112 36 190 96 212-22-80-24-174-24-270 0-178-84-310-280-310Z" fill="#6bc618" />
		<g fill="#ffffff" stroke="#14220f" stroke-width="34"><circle cx="396" cy="520" r="100" /><circle cx="628" cy="520" r="100" /></g>
		<path d="M492 504q20-18 40 0" fill="none" stroke="#14220f" stroke-width="32" />
		{#if mood === 'proud'}
			<path d="M352 540q44-60 88 0M584 540q44-60 88 0" fill="none" stroke="#14220f" stroke-width="28" stroke-linecap="round" />
			<path d="M446 668h132q-8 66-66 66t-66-66Z" fill="#14220f" /><path d="M478 716q34-22 68 0-14 18-34 18t-34-18Z" fill="#f4727a" />
		{:else if mood === 'sleepy'}
			<path d="M352 526q44 30 88 0M584 526q44 30 88 0" fill="none" stroke="#14220f" stroke-width="26" stroke-linecap="round" />
			<ellipse cx="512" cy="696" rx="24" ry="18" fill="#14220f" />
		{:else}
			<g class="eyes" transform={mood === 'thinking' ? 'translate(14 -34)' : undefined}>
				<g fill="#14220f"><circle cx="406" cy="528" r="36" /><circle cx="618" cy="528" r="36" /></g>
				<g fill="#ffffff"><circle cx="418" cy="514" r="12" /><circle cx="630" cy="514" r="12" /></g>
			</g>
			<path d={mood === 'thinking' ? 'M478 700q34-18 68 0' : 'M456 682q56 46 112 0'} fill="none" stroke="#14220f" stroke-width="24" stroke-linecap="round" />
		{/if}
		<g transform="translate(738 262) scale(1.3)"><g class="flower">
			<g fill="#e5327f" stroke="#16301c" stroke-width="8">{#each [0, 72, 144, 216, 288] as a (a)}<ellipse cy="-52" rx="34" ry="46" transform="rotate({a})" />{/each}</g><circle r="28" fill="#ffe9a8" />
		</g></g>
	</g>
</svg>

<style>
	svg { display: block; flex: none; overflow: visible; }
	.head { transform-origin: 512px 800px; animation: nod 5s ease-in-out infinite; }
	.flower { animation: sway 4s ease-in-out infinite; }
	.eyes { transform-box: fill-box; transform-origin: center; animation: blink 5s infinite; }
	.proud .head { animation: cheer 700ms var(--ease) 2; }
	.thinking .head { animation-duration: 2.4s; }
	@keyframes nod { 50% { transform: rotate(1.6deg); } }
	@keyframes sway { 50% { transform: rotate(14deg); } }
	@keyframes blink { 0%, 95%, 100% { scale: 1 1; } 97.5% { scale: 1 0.1; } }
	@keyframes cheer { 30% { transform: translateY(-46px) rotate(-3deg); } 65% { transform: translateY(0) rotate(3deg); } }
	@media (prefers-reduced-motion: reduce) { .head, .flower, .eyes { animation: none !important; } }
</style>
