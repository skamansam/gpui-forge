<script lang="ts">
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';

	// The editor became the playground — keep old links (and their #share
	// payloads) landing in the right place.
	onMount(() => goto(`${resolve('/playground')}${location.hash}`, { replaceState: true }));
</script>

<svelte:head><title>Playground — GPUI Forge</title></svelte:head>

<p style="padding: 24px;">
	This page moved to the <a href={resolve('/playground')}>playground</a>.
</p>
