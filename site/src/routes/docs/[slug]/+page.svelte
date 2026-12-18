<script lang="ts">
	import { mount, unmount } from 'svelte';
	import Canvas from '#lib/Canvas.svelte';
	import { demos } from '#lib/demos.ts';

	let { data } = $props();
	let article: HTMLElement;

	// Upgrade each tutorial screenshot to a live canvas. The img inside the
	// placeholder is the loading and no-JS fallback — it fades out once the
	// WASM renderer reports ready. $effect re-runs when navigating between
	// doc pages reuses this component.
	$effect(() => {
		data.doc;
		const mounted: Record<string, unknown>[] = [];
		for (const slot of article.querySelectorAll<HTMLElement>('.live-demo')) {
			const demo = demos[slot.dataset.demo ?? ''];
			if (!demo) continue;
			slot.classList.add('live');
			slot.style.height = demo.height ?? '460px';
			mounted.push(
				mount(Canvas, {
					target: slot,
					props: {
						yaml: demo.yaml,
						bindings: demo.state,
						height: '100%',
						term: demo.term,
						onready: () => slot.classList.add('ready'),
						onfailed: () => slot.classList.add('failed')
					}
				})
			);
		}
		return () => mounted.forEach((m) => void unmount(m));
	});
</script>

<svelte:head><title>{data.doc.title} — GPUI Forge</title></svelte:head>

<!-- The HTML is rendered at build time from docs/ in this repository. -->
<!-- eslint-disable-next-line svelte/no-at-html-tags -->
<article bind:this={article}>
	{@html data.doc.html}
	<footer class="note">
		While I have been doing software development since the 1990s, I have enlisted the help of
		<a href="https://devin.ai">Devin</a> and vibecoded this app into existence. If you notice
		anything wrong or see any bugs, please use the
		<a href="https://github.com/skamansam/gpui-forge/issues">gpui-forge GitHub issue reporting</a>
		to do so and I will attend to it as soon as I can. Thank you — I hope this app helps you in
		some small way.
	</footer>
</article>

<style>
	article :global(h1) { margin-top: 0; }
	article :global(h2[id]),
	article :global(h3[id]) { scroll-margin-top: 80px; }
	article :global(.live-demo) { position: relative; margin: 16px 0; }
	article :global(.live-demo.live img) { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; object-position: top; transition: opacity 300ms; }
	article :global(.live-demo.live.ready img) { opacity: 0; }
	article :global(.live-demo.live.failed .canvas) { display: none; }
	.note { margin-top: 48px; padding-top: 16px; border-top: 1px solid var(--border); color: var(--muted); font-size: 13px; line-height: 1.6; font-style: italic; }
</style>
