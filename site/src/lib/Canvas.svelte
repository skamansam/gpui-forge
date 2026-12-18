<!--
	A live gpui-kit canvas (crates/forge-web-canvas compiled to WASM). GPUI draws into a
	canvas on <body>, so the canvas runs in an iframe and this component talks to it with
	postMessage. See static/canvas/index.html.
-->
<script lang="ts" module>
	export type Diagnostic = { line: number; col: number; message: string; hint: string | null };
</script>

<script lang="ts">
	import { asset } from '$app/paths';
	import { onMount, untrack } from 'svelte';

	let {
		yaml,
		bindings = undefined,
		height = '360px',
		base = 'gpui-kit',
		dark = true,
		themeJson = undefined,
		term = undefined,
		ondiagnostics = undefined,
		onhook = undefined,
		onstate = undefined,
		onready = undefined,
		onfailed = undefined
	}: {
		yaml: string;
		bindings?: unknown;
		height?: string;
		base?: string;
		dark?: boolean;
		themeJson?: string | undefined;
		term?: { id: string; frames: string[]; cols?: number; rows?: number; interval?: number } | undefined;
		ondiagnostics?: (d: Diagnostic[]) => void;
		onhook?: (call: string) => void;
		onstate?: (state: unknown) => void;
		onready?: () => void;
		onfailed?: () => void;
	} = $props();

	let frame: HTMLIFrameElement;
	let ready = $state(false);
	let gaveUp = $state(false);

	// The iframe URL keeps the theme the page opened with — live toggles go
	// through `forge:theme` so a flip never reloads the WASM bundle.
	const initialDark = untrack(() => dark);

	// A base switch swaps the iframe's bundle — wait for the new `ready`.
	$effect(() => {
		base;
		ready = false;
		gaveUp = false;
	});

	const post = (message: object) => frame?.contentWindow?.postMessage(message, '*');

	// State replaces the canvas's bindings (and resets its inputs), so it only goes out when it
	// changes. YAML edits re-render against the current state. The `yaml` read skips tracking —
	// otherwise a YAML edit would fire this effect too and reset state on every keystroke.
	$effect(() => {
		const s = $state.snapshot(bindings);
		if (ready) untrack(() => post({ type: 'forge:render', yaml, state: s ?? {} }));
	});
	$effect(() => {
		if (ready) post({ type: 'forge:render', yaml });
	});
	// A theme toggle reaches a live canvas — the iframe also reads `?theme=`
	// on (re)load so the first frame starts in the right mode. `themeJson`
	// carries a theme file the editor posts for bases that take one.
	$effect(() => {
		if (ready) post({ type: 'forge:theme', dark, json: themeJson });
	});

	// A canned terminal session replays into a `mode: stream` pane: one
	// `forge:term_frame` message per frame, on the pane's own clock.
	$effect(() => {
		if (!ready || !term) return;
		const timers = term.frames.map((data, i) =>
			setTimeout(
				() =>
					post({
						type: 'forge:term_frame',
						id: term.id,
						seq: i + 1,
						cols: term.cols ?? 80,
						rows: term.rows ?? 24,
						data
					}),
				400 + i * (term.interval ?? 350)
			)
		);
		return () => timers.forEach(clearTimeout);
	});

	onMount(() => {
		const listen = ({ source, data }: MessageEvent) => {
			if (source !== frame?.contentWindow) return;
			if (data.type === 'forge:ready') {
				// `ready` still true means the iframe self-reloaded after a crash —
				// the effects below do not refire, so push the doc again by hand.
				if (ready)
					untrack(() => {
						post({ type: 'forge:theme', dark, json: themeJson });
						post({ type: 'forge:render', yaml, state: $state.snapshot(bindings) ?? {} });
					});
				ready = true;
				onready?.();
			}
			else if (data.type === 'forge:diagnostics') ondiagnostics?.(data.diagnostics);
			else if (data.type === 'forge:hook') onhook?.(data.call);
			else if (data.type === 'forge:state') onstate?.(data.state);
		};
		addEventListener('message', listen);
		// A prerendered iframe can finish loading before this component hydrates and miss its
		// `ready`, so ask until it answers. Give up after two minutes — a canvas that
		// cannot start (no WebGPU/WebGL2) never answers, and polling forever is waste.
		let attempts = 0;
		const hello = setInterval(() => {
			if (ready || ++attempts > 400) {
				if (!ready) {
					gaveUp = true;
					onfailed?.();
				}
				clearInterval(hello);
			} else post({ type: 'forge:hello' });
		}, 300);
		return () => {
			clearInterval(hello);
			removeEventListener('message', listen);
		};
	});
</script>

<div class="canvas" style:height>
	<iframe bind:this={frame} src={asset('canvas/index.html') + `?base=${base}&theme=${initialDark ? 'dark' : 'light'}`} title="{base} canvas"></iframe>
	{#if !ready}<div class="loading">{gaveUp ? 'The live preview could not start — your browser could not initialise its canvas.' : `Loading the ${base} canvas…`}</div>{/if}
</div>

<style>
	.canvas { position: relative; width: 100%; background: #0a0a0a; }
	iframe { width: 100%; height: 100%; border: 0; display: block; }
	.loading { position: absolute; inset: 0; display: grid; place-items: center; color: var(--muted); font-size: 13px; }
</style>
