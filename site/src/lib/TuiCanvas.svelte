<!--
	A real terminal for the ratatui twin (#137). The WASM canvas renders each
	frame as ANSI and xterm.js draws it. Colors, modifiers, box glyphs and
	cursor all behave like the desktop app's embedded terminal. Keystrokes and
	pointer cells feed back into the session's view, so docs are interactive.
	No iframe — the ratatui bundle is a pure function call.
-->
<script lang="ts">
	import { asset } from '$app/paths';
	import { onMount } from 'svelte';
	import type { Diagnostic } from '#lib/Canvas.svelte';
	import type { Terminal } from '@xterm/xterm';

	type Glue = {
		term_open?: (id: string, yaml: string, state: string, w: number, h: number) => string;
		term_key?: (id: string, key: string) => string;
		term_mouse?: (id: string, kind: string, col: number, row: number) => string;
		term_resize?: (id: string, w: number, h: number) => string;
		term_close?: (id: string) => void;
		default?: () => Promise<unknown>;
	};

	let {
		yaml,
		bindings = undefined,
		height = '360px',
		ondiagnostics = undefined
	}: {
		yaml: string;
		bindings?: unknown;
		height?: string;
		ondiagnostics?: (d: Diagnostic[]) => void;
	} = $props();

	const COLS = 90;
	const ROWS = 30;
	// Several terminals can live on one page — the session id keeps each one
	// bound to its own view inside the shared wasm module.
	const session = `tui-${Math.random().toString(36).slice(2)}`;

	let host = $state<HTMLDivElement | undefined>(undefined);
	let ready = $state(false);
	let missing = $state(false);
	let glue = $state<Glue | undefined>(undefined);
	let term: Terminal | undefined;

	// Write a {ansi, diagnostics} frame JSON into the terminal.
	function write(json: string) {
		try {
			const out = JSON.parse(json);
			if (term && typeof out.ansi === 'string') {
				term.reset();
				term.write(out.ansi);
			}
			if (out.diagnostics) ondiagnostics?.(out.diagnostics);
		} catch {
			/* bad frame — leave the terminal as is */
		}
	}

	onMount(() => {
		let disposed = false;
		let observer: ResizeObserver | undefined;
		let local: Terminal | undefined;

		(async () => {
			let mod: Glue;
			try {
				mod = (await import(
					/* @vite-ignore */ asset('canvas/pkg/ratatui/forge_web_canvas.js')
				)) as Glue;
				await mod.default?.();
			} catch {
				if (!disposed) missing = true;
				return;
			}
			const { Terminal } = await import('@xterm/xterm');
			const { FitAddon } = await import('@xterm/addon-fit');
			await import('@xterm/xterm/css/xterm.css');
			if (disposed || !host) return;

			glue = mod;
			const fit = new FitAddon();
			local = new Terminal({
				cols: COLS,
				rows: ROWS,
				fontFamily: 'var(--mono, monospace)',
				fontSize: 12,
				lineHeight: 1.2,
				convertEol: false,
				theme: { background: '#0a0a0a' }
			});
			local.loadAddon(fit);
			local.open(host);
			term = local;
			ready = true;
			write(
				mod.term_open?.(session, yaml, JSON.stringify(bindings ?? {}), local.cols, local.rows) ??
					'{}'
			);

			// xterm speaks raw input. The runtime's on_key vocabulary wants names.
			local.onData((data) => {
				if (!glue?.term_key) return;
				const name = keyName(data);
				if (name !== null) {
					write(glue.term_key(session, name));
				} else if (data.length > 1 && !data.startsWith('\x1b')) {
					// Pasted or IME text arrives as one payload — feed it a key
					// at a time and paint only the final frame.
					let frame = '';
					for (const ch of data) {
						const n = keyName(ch);
						if (n !== null) frame = glue.term_key(session, n);
					}
					if (frame) write(frame);
				}
			});

			// A click maps to the cell under it — the view's pointer map resolves it.
			local.element?.addEventListener('mousedown', (e) => {
				if (!glue?.term_mouse || !local?.element) return;
				const rect = local.element.getBoundingClientRect();
				const col = Math.floor(((e.clientX - rect.left) / rect.width) * local.cols);
				const row = Math.floor(((e.clientY - rect.top) / rect.height) * local.rows);
				write(glue.term_mouse(session, 'down', col, row));
			});

			observer = new ResizeObserver(() => {
				fit.fit();
				if (glue?.term_resize && local)
					write(glue.term_resize(session, local.cols, local.rows));
			});
			observer.observe(host);
		})();

		return () => {
			disposed = true;
			observer?.disconnect();
			glue?.term_close?.(session);
			local?.dispose();
		};
	});

	// Re-open the session when the document or its bindings change.
	$effect(() => {
		if (!ready || !glue?.term_open || !yaml) return;
		write(
			glue.term_open(session, yaml, JSON.stringify(bindings ?? {}), term?.cols ?? COLS, term?.rows ?? ROWS)
		);
	});

	// xterm onData → the runtime's on_key vocabulary.
	function keyName(data: string): string | null {
		if (data.length === 1) {
			if (data === '\r') return 'Enter';
			if (data === '\t') return 'Tab';
			if (data === '\x7f') return 'Backspace';
			if (data === '\x1b') return 'Esc';
			if (data >= ' ') return data;
			return null;
		}
		if (data === '\x1b[Z') return 'BackTab';
		if (data === '\x1b[A') return 'Up';
		if (data === '\x1b[B') return 'Down';
		if (data === '\x1b[C') return 'Right';
		if (data === '\x1b[D') return 'Left';
		if (data === '\x1b[H' || data === '\x1b[1~' || data === '\x1bOH') return 'Home';
		if (data === '\x1b[F' || data === '\x1b[4~' || data === '\x1bOF') return 'End';
		if (data === '\x1b[3~') return 'Delete';
		if (data === '\x1b[5~') return 'PageUp';
		if (data === '\x1b[6~') return 'PageDown';
		return null;
	}
</script>

<div class="tui" style:height>
	{#if missing}
		<div class="muted">ratatui canvas not built — run site/scripts/build-canvas.sh</div>
	{:else if !ready}
		<div class="muted">Loading the ratatui canvas…</div>
	{/if}
	<div class="term" bind:this={host}></div>
</div>

<style>
	.tui { position: relative; width: 100%; background: #0a0a0a; overflow: hidden; }
	.term { position: absolute; inset: 0; padding: 8px 12px; }
	.term :global(.xterm) { height: 100%; }
	.muted { position: absolute; inset: 0; display: grid; place-items: center; color: var(--muted); font-size: 13px; }
</style>
