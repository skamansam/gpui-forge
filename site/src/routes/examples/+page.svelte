<script lang="ts">
	import { resolve } from '$app/paths';
	import Canvas from '#lib/Canvas.svelte';
	import TuiCanvas from '#lib/TuiCanvas.svelte';
	import YamlEditor from '#lib/YamlEditor.svelte';
	import { examples, showcases } from '#lib/examples.ts';

	let tab = $state<Record<string, 'yaml' | 'rust'>>({});
	const share = (yaml: string, state: unknown) =>
		`${resolve('/playground')}#${encode(JSON.stringify({ yaml, state }))}`;
	const encode = (s: string) => btoa(String.fromCharCode(...new TextEncoder().encode(s)));
</script>

<svelte:head><title>Examples — GPUI Forge</title></svelte:head>

<div class="page">
	<h1>Examples</h1>
	<p class="lead">
		Each example shows the Forge file, the view gpui-kit renders from it, and roughly what the same
		view looks like written by hand in Rust.
	</p>
	{#each examples as ex (ex.slug)}
		<section id={ex.slug}>
			<h2>{ex.title}</h2>
			<p>{ex.summary} <a href={share(ex.yaml, ex.state)}>Open in the playground →</a></p>
			<div class="grid">
				<div class="panel">
					<div class="panel-title">
						<span>
							<button class:on={(tab[ex.slug] ?? 'yaml') === 'yaml'} onclick={() => (tab[ex.slug] = 'yaml')}>{ex.slug}.forge.yaml</button>
							<button class:on={tab[ex.slug] === 'rust'} onclick={() => (tab[ex.slug] = 'rust')}>hand-written Rust</button>
						</span>
					</div>
					{#if tab[ex.slug] === 'rust'}
						<pre class="rust">{ex.rust}</pre>
					{:else}
						<YamlEditor value={ex.yaml} readonly height="420px" />
					{/if}
				</div>
				<div class="panel">
					<div class="panel-title"><span>rendered by gpui-kit</span></div>
					<Canvas yaml={ex.yaml} bindings={ex.state} height="420px" />
				</div>
			</div>
		</section>
	{/each}

	<h2 class="sets">Widget sets</h2>
	<p class="lead">
		Every add-on library Forge Studio ships, as the
		<code>examples/*.forge.yaml</code> demo its Welcome tab opens. Each renders live: <code>gpui-kit</code>
		docs on the WASM canvas above, and the ratatui docs in a real terminal
		(xterm.js — click one and type). <code>video.Player</code> swaps its
		native GStreamer pipeline for a browser <code>&lt;video&gt;</code> overlay
		on the web. Open them in Studio
		(<code>cargo xtask studio</code> → Gallery) to run them natively.
	</p>
	{#each showcases as s (s.slug)}
		<section id={s.slug}>
			<h3>{s.title}</h3>
			<p>{s.summary}</p>
			<div class="grid">
				<div class="panel">
					<div class="panel-title"><span>{s.slug}.forge.yaml</span></div>
					<YamlEditor value={s.yaml} readonly height="360px" />
				</div>
				<div class="panel">
					<div class="panel-title"><span>{s.base === 'ratatui' ? 'interactive terminal' : s.base === 'native' ? 'native only' : s.base ? `rendered by ${s.base}` : 'rendered by gpui-kit'}</span></div>
					{#if s.base === 'ratatui'}
						<TuiCanvas yaml={s.yaml} height="360px" />
					{:else if s.base === 'native'}
						<div class="native">no web canvas for this base. Open in Studio (<code>cargo xtask studio</code>) to run it</div>
					{:else}
						<Canvas yaml={s.yaml} base={s.base ?? 'gpui-kit'} height="360px" />
					{/if}
				</div>
			</div>
		</section>
	{/each}
</div>

<style>
	.page { max-width: 1200px; margin: 0 auto; padding: 32px 24px 80px; }
	.lead { color: var(--muted); }
	.sets { margin-top: 64px; }
	section { margin-top: 40px; }
	.grid { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
	.panel-title button { background: none; border: 0; color: var(--muted); font: inherit; text-transform: inherit; letter-spacing: inherit; cursor: pointer; padding: 0 8px 0 0; }
	.panel-title button.on { color: var(--fg); }
	pre.rust { margin: 0; border: 0; border-radius: 0; height: 420px; }
	.native { display: grid; place-items: center; height: 360px; color: var(--muted); font-size: 13px; text-align: center; padding: 0 24px; }
	@media (max-width: 900px) { .grid { grid-template-columns: 1fr; } }
</style>
