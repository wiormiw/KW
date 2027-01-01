<script lang="ts">
	let { color }: { color?: string } = $props();
</script>

<span class="leaf" style:background={color ?? 'var(--control)'}></span>

<style>
	.leaf { display: inline-block; width: 10px; height: 10px; border-radius: 0 7px 0 7px; flex: none; }
</style>
