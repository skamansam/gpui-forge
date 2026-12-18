<script lang="ts">
	import { parse as parseYaml, isMap } from 'yaml';
	import { resolve, asset } from '$app/paths';
	import { onMount } from 'svelte';
	import Canvas, { type Diagnostic } from '#lib/Canvas.svelte';
	import TuiCanvas from '#lib/TuiCanvas.svelte';
	import YamlEditor from '#lib/YamlEditor.svelte';
	import Diagnostics from '#lib/Diagnostics.svelte';
	import { examples, showcases } from '#lib/examples.ts';
	import * as F from '#lib/forge-doc.ts';

	type Prop = { type?: string; values?: string[]; default?: unknown; summary?: string } | string;
	type Element = { summary?: string; content?: string; icon?: string; group?: string; props?: Record<string, Prop>; children?: unknown };
	type Base = { id: string; name?: string; catalog?: string; wasm?: boolean; wasm_note?: string; libraries?: Record<string, unknown> };

	// The shipped registry — every `bases/*.base.yaml` manifest and every
	// `catalogs/*.catalog.yaml`, keyed by library id (#98 base picker).
	const baseFiles = import.meta.glob('../../../../bases/*.base.yaml', {
		query: '?raw', import: 'default', eager: true,
	});
	const catalogFiles = import.meta.glob('../../../../catalogs/*.catalog.yaml', {
		query: '?raw', import: 'default', eager: true,
	});
	const bases: Base[] = Object.values(baseFiles).map((s) => parseYaml(s as string));
	const catalogs: Record<string, Record<string, Element>> = Object.fromEntries(
		Object.values(catalogFiles).map((s) => {
			const m = parseYaml(s as string);
			return [m.library, m.elements];
		}),
	);

	let yaml = $state(examples[0].yaml);
	let selected = $state<number[]>([]);
	let diagnostics = $state<Diagnostic[]>([]);
	let hooks = $state<string[]>([]);
	let undoStack = $state<string[]>([]);
	let redoStack = $state<string[]>([]);
	let fileInput: HTMLInputElement;
	// The gpui-kit icon set staged with the canvas — the same set `type: icon`
	// props resolve against in Studio. `resolve('/')` keeps the paths right
	// under a non-empty `paths.base` deployment.
	const canvasAsset = (p: string) => `${resolve('/')}canvas/assets/${p}`;
	let iconNames = $state<string[]>([]);
	let paletteQuery = $state('');
	// Per-group collapsed state for the palette accordion. A live search
	// forces every matching section open (#197 review) — toggles during the
	// search are programmatic, so only manual toggles while idle are recorded.
	let paletteOpen = $state<Record<string, boolean>>({});

	// The playground's state tooling (#130): a JSON editor seeds the canvas's
	// bindings, and the canvas reports its live state back.
	let stateText = $state('{}');
	let bindings = $state<unknown>({});
	let liveState = $state<unknown>({});
	let stateError = $state('');

	const STORE = 'forge-editor-doc';
	if (typeof localStorage !== 'undefined' && localStorage.getItem(STORE)) {
		yaml = localStorage.getItem(STORE)!;
	}
	$effect(() => {
		localStorage.setItem(STORE, yaml);
	});

	// Preview theme — persists across pages that embed a canvas, and reaches
	// the iframe as `?theme=` on load plus a `forge:theme` post on toggle.
	const STORE_THEME = 'forge-canvas-theme';
	let dark = $state(
		typeof localStorage !== 'undefined'
			? (localStorage.getItem(STORE_THEME) ?? 'dark') === 'dark'
			: true,
	);
	$effect(() => {
		localStorage.setItem(STORE_THEME, dark ? 'dark' : 'light');
	});

	// Theme editor — pick a bundled theme variant (`cargo xtask schemas` emits
	// by `cargo xtask schemas`) or post a custom edit. Both persist.
	const STORE_TPICK = 'forge-canvas-theme-pick';
	const STORE_TJSON = 'forge-canvas-theme-json';
	type ThemeVariant = { name: string; mode: string; colors?: Record<string, string> };
	let themeFiles: { file: string; doc: { name?: string; themes?: ThemeVariant[] } }[] = $state([]);
	let themePick = $state(
		typeof localStorage !== 'undefined' ? (localStorage.getItem(STORE_TPICK) ?? '') : '',
	);
	let themeJsonCustom = $state(
		typeof localStorage !== 'undefined' ? (localStorage.getItem(STORE_TJSON) ?? '') : '',
	);
	let showThemeEditor = $state(false);
	let themeDraft = $state('');
	let themeError = $state('');

	const themeVariants = $derived(
		themeFiles.flatMap((f, fi) =>
			(f.doc.themes ?? []).map((v, vi) => ({ fi, vi, label: `${f.doc.name ?? f.file} — ${v.name}`, mode: v.mode })),
		),
	);
	const themeJson = $derived.by(() => {
		if (themePick === 'custom') return themeJsonCustom || undefined;
		const [fi, vi] = themePick.split(':').map(Number);
		const v = themeFiles[fi]?.doc?.themes?.[vi];
		return v ? JSON.stringify({ name: themeFiles[fi].doc.name, themes: [v] }) : undefined;
	});

	function pickTheme(value: string) {
		themePick = value;
		localStorage.setItem(STORE_TPICK, value);
		if (value !== 'custom' && value !== '') {
			const [fi, vi] = value.split(':').map(Number);
			dark = themeFiles[fi]?.doc?.themes?.[vi]?.mode === 'dark';
		}
	}

	function openThemeEditor() {
		const [fi, vi] = themePick.split(':').map(Number);
		const v = themeFiles[fi]?.doc?.themes?.[vi];
		themeDraft =
			themePick === 'custom' && themeJsonCustom
				? themeJsonCustom
				: v
					? JSON.stringify(v, null, 2)
					: JSON.stringify({ name: 'My theme', mode: dark ? 'dark' : 'light', colors: {} }, null, 2);
		themeError = '';
		showThemeEditor = !showThemeEditor;
	}

	function applyThemeDraft() {
		try {
			const parsed = JSON.parse(themeDraft);
			themeJsonCustom = JSON.stringify(parsed);
			localStorage.setItem(STORE_TJSON, themeJsonCustom);
			themePick = 'custom';
			localStorage.setItem(STORE_TPICK, 'custom');
			if (parsed.mode) dark = parsed.mode === 'dark';
			else if (parsed.themes?.[0]?.mode) dark = parsed.themes[0].mode === 'dark';
			themeError = '';
		} catch (e) {
			themeError = String(e);
		}
	}

	const doc = $derived(F.parse(yaml));
	const root = $derived(doc ? F.tree(doc) : null);
	const node = $derived(doc ? F.nodeAt(doc, selected) : null);
	const key = $derived(node ? F.elementKey(node) : undefined);

	// The doc's declared base (first registered when undeclared) drives the
	// palette: its catalog plus every `use:`-imported library the base marks
	// compatible. `forge.*` intrinsics stay out of the palette.
	const docBase = $derived(String(doc?.get('base') ?? ''));
	// No `base:` in the doc → fall back to gpui-kit (the canonical set), then
	// any wasm-capable base — never an alphabetical native-only base.
	const baseId = $derived(
		bases.some((b) => b.id === docBase)
			? docBase
			: (bases.find((b) => b.id === 'gpui-kit' && b.wasm) ?? bases.find((b) => b.wasm))?.id ??
					'gpui-kit'
	);
	const baseDef = $derived(bases.find((b) => b.id === baseId));
	const catalog = $derived(catalogs[baseDef?.catalog ?? 'gpui-kit'] ?? {});
	const libs = $derived.by(() => {
		const out: { id: string; tag: string; elements: Record<string, Element> }[] = [
			{ id: baseId, tag: '', elements: catalog },
		];
		const use = doc?.get('use');
		const compatible = new Set(Object.keys(baseDef?.libraries ?? {}));
		if (isMap(use)) {
			for (const it of use.items) {
				const alias = String((it.key as { value?: string })?.value ?? it.key);
				const lib = String((it.value as { value?: string })?.value ?? it.value);
				if (lib === 'forge' || !compatible.has(lib) || !catalogs[lib]) continue;
				out.push({ id: `${alias} (${lib})`, tag: `${alias}.`, elements: catalogs[lib] });
			}
		}
		return out;
	});

	const def = $derived(key ? catalog[F.elementName(key)] : undefined);
	const canHaveChildren = $derived(!!def?.children);

	// The palette as collapsible groups — each element's `group:` field forms an
	// accordion section per library, like the desktop palette (#130).
	const paletteGroups = $derived(
		libs
			.map((lib) => {
				const q = paletteQuery.trim().toLowerCase();
				const groups: [string, [string, Element][]][] = [];
				for (const [name, el] of Object.entries(lib.elements)) {
					if (q && !name.toLowerCase().includes(q)) continue;
					const g = (el as { group?: string }).group ?? 'Elements';
					const found = groups.find(([label]) => label === g);
					if (found) found[1].push([name, el]);
					else groups.push([g, [[name, el]]]);
				}
				// Sections and widget names sort alphabetically — same order the
				// desktop palette applies.
				groups.sort((a, b) => a[0].localeCompare(b[0]));
				for (const [, els] of groups) els.sort((a, b) => a[0].localeCompare(b[0]));
				return { ...lib, groups };
			})
			.filter((lib) => !paletteQuery.trim() || lib.groups.length > 0),
	);

	// `state:` decls seed the canvas bindings — `user.name: string` becomes
	// `{user: {name: ''}}` — so bound widgets work for any document (#130).
	function seedState(): Record<string, unknown> {
		const st = doc?.get('state');
		const out: Record<string, unknown> = {};
		if (!isMap(st)) return out;
		for (const it of st.items) {
			const path = String((it.key as { value?: string })?.value ?? it.key);
			const ty = String((it.value as { value?: string })?.value ?? it.value ?? '');
			const leaf = ty.startsWith('enum') ? (ty.match(/\(([^|)]+)/)?.[1] ?? '') :
				ty === 'bool' ? false : ty === 'number' ? 0 : ty === 'list' ? [] : '';
			let cur = out;
			const parts = path.split('.');
			for (const p of parts.slice(0, -1)) cur = (cur[p] ??= {}) as Record<string, unknown>;
			cur[parts.at(-1)!] = leaf;
		}
		return out;
	}
	function seedFromDoc(state?: unknown) {
		const seeded = state ?? seedState();
		stateText = JSON.stringify(seeded, null, 2);
		applyState();
	}
	function applyState() {
		try { bindings = JSON.parse(stateText); liveState = bindings; stateError = ''; }
		catch (e) { stateError = (e as Error).message; }
	}

	const propType = (p: Prop) => (typeof p === 'string' ? p : (p.type ?? 'string'));
	const same = (a: number[], b: number[]) => a.length === b.length && a.every((x, i) => x === b[i]);

	/** Applies a structural edit to a fresh parse of the text and writes the text back. */
	function edit(change: (d: NonNullable<typeof doc>) => void) {
		const d = F.parse(yaml);
		if (!d) return;
		const before = yaml;
		change(d);
		const after = F.stringify(d);
		if (after === before) return;
		undoStack = [...undoStack.slice(-99), before];
		redoStack = [];
		yaml = after;
	}
	function undo() { if (undoStack.length) { redoStack = [...redoStack, yaml]; yaml = undoStack.pop()!; } }
	function redo() { if (redoStack.length) { undoStack = [...undoStack, yaml]; yaml = redoStack.pop()!; } }

	function onKey(e: KeyboardEvent) {
		if ((e.target as HTMLElement)?.tagName.match(/INPUT|TEXTAREA|SELECT|CODEMIRROR/)) return;
		if (e.key === 'Delete' && selected.length) { e.preventDefault(); edit((d) => F.removeNode(d, selected)); selected = selected.slice(0, -1); }
		if (!e.ctrlKey && !e.metaKey) return;
		if (e.key === 'z' && !e.shiftKey) { e.preventDefault(); undo(); }
		if (e.key === 'y' || (e.key === 'z' && e.shiftKey)) { e.preventDefault(); redo(); }
		if (e.key === 's') { e.preventDefault(); download(); }
	}

	const stamp = () => new Date().toISOString().slice(0, 10);
	function downloadText(name: string, text: string, type: string) {
		const a = document.createElement('a');
		a.href = URL.createObjectURL(new Blob([text], { type }));
		a.download = name;
		a.click();
		URL.revokeObjectURL(a.href);
	}
	function download() {
		const meta = doc?.get('meta');
		const title = isMap(meta) ? F.getText(meta, 'title') : '';
		const slug = title.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '');
		downloadText(`${slug || 'doc'}-${stamp()}.forge.yaml`, yaml, 'text/yaml');
	}
	function exportJson() {
		const j = F.toJson(yaml);
		if (j) downloadText(`doc-${stamp()}.json`, j, 'application/json');
	}
	let copied = $state(false);
	const encode = (s: string) => btoa(String.fromCharCode(...new TextEncoder().encode(s)));
	const decode = (s: string) => new TextDecoder().decode(Uint8Array.from(atob(s), (c) => c.charCodeAt(0)));
	// Examples and the widget-set demos share one picker (#130). Entries group
	// by the document's `base:` — a `use:` demo still previews on its base's
	// canvas — and sort by title inside each group.
	type Entry = { title: string; yaml: string; state: unknown; group: string };
	const docBaseOf = (y: string) => y.match(/^base:\s*(\S+)/m)?.[1] ?? 'gpui-kit';
	const entries: Entry[] = [
		...examples.map((e) => ({ title: e.title, yaml: e.yaml, state: e.state, group: docBaseOf(e.yaml) })),
		...showcases.map((s) => ({
			title: s.alias ? `${s.title} (${s.alias})` : s.title,
			yaml: s.yaml,
			state: undefined as unknown,
			group: docBaseOf(s.yaml),
		})),
	];
	const baseName = (id: string) => bases.find((b) => b.id === id)?.name ?? id;
	const entryGroups = [...new Set(entries.map((e) => e.group))]
		.sort((a, b) => (a === 'gpui-kit' ? -1 : b === 'gpui-kit' ? 1 : a.localeCompare(b)))
		.map((g) => ({
			label: baseName(g),
			items: entries
				.map((e, i) => ({ e, i }))
				.filter(({ e }) => e.group === g)
				.sort((x, y) => x.e.title.localeCompare(y.e.title)),
		}));

	// The doc text survives a refresh via STORE — remember which example it
	// came from so the picker can show the same selection (#…).
	const STORE_EX = 'forge-editor-example';
	let exIndex = $state(
		typeof localStorage !== 'undefined' ? +(localStorage.getItem(STORE_EX) ?? -1) : -1,
	);
	function loadExample(i: number) {
		if (i < 0 || !entries[i]) return;
		exIndex = i;
		localStorage.setItem(STORE_EX, String(i));
		yaml = entries[i].yaml;
		seedFromDoc(entries[i].state);
	}
	function reset() {
		undoStack = [];
		redoStack = [];
		selected = [];
		hooks = [];
		loadExample(0);
	}
	async function share() {
		history.replaceState(null, '', `#${encode(JSON.stringify({ yaml, state: liveState }))}`);
		await navigator.clipboard?.writeText(location.href);
		copied = true;
		setTimeout(() => (copied = false), 1500);
	}
	onMount(async () => {
		try {
			themeFiles = await (await fetch(asset('themes.json'))).json();
		} catch {
			themeFiles = [];
		}
	});

	onMount(() => {
		fetch(canvasAsset('icons.txt'))
			.then((r) => (r.ok ? r.text() : ''))
			.then((t) => { if (t) iconNames = t.trim().split('\n').filter(Boolean); })
			.catch(() => {});
		if (location.hash.length > 1) {
			try {
				const shared = JSON.parse(decode(location.hash.slice(1)));
				if (typeof shared.yaml === 'string') yaml = shared.yaml;
				if (shared.state !== undefined) {
					stateText = JSON.stringify(shared.state, null, 2);
					applyState();
					return;
				}
			} catch { /* keep the default */ }
		}
		seedFromDoc();
	});
	async function openFile(e: Event) {
		const file = (e.target as HTMLInputElement).files?.[0];
		if (!file) return;
		exIndex = -1;
		localStorage.removeItem(STORE_EX);
		const text = await file.text();
		if (file.name.endsWith('.json')) {
			const d = F.fromJson(text);
			if (d) { yaml = F.stringify(d); } else { alert('Not a forge JSON document'); }
		} else {
			yaml = text;
		}
		seedFromDoc();
		(e.target as HTMLInputElement).value = '';
	}

	function dropAt(path: number[], e: DragEvent) {
		const name = e.dataTransfer?.getData('forge-element');
		if (!name) return;
		e.preventDefault();
		// Drop on a container inserts inside. On a leaf it lands next to it.
		const m = F.nodeAt(doc!, path);
		const el = m && catalog[F.elementName(F.elementKey(m) ?? '') ?? ''];
		const target = el?.children ? path : path.slice(0, -1);
		if (target.length) edit((d) => F.addChild(d, target, name));
		selected = target;
	}
	const at = (d: NonNullable<typeof doc>) => F.nodeAt(d, selected)!;
</script>

<svelte:head><title>Playground — GPUI Forge</title></svelte:head>
<svelte:window onkeydown={onKey} />

{#snippet branch(n: F.TreeNode)}
	<li>
		<button class="node" class:sel={same(n.path, selected)} onclick={() => (selected = n.path)}
		ondragover={(e) => e.preventDefault()} ondrop={(e) => dropAt(n.path, e)}>{n.key}</button>
		{#if n.children.length}<ul>{#each n.children as c (c.path.join('.'))}{@render branch(c)}{/each}</ul>{/if}
	</li>
{/snippet}

<div class="editor">
	<p class="parity-note">
		This is the <strong>playground</strong> — it composes and previews single documents. File IO,
		native menus, host previews, real dialog windows, themes and project manifests live in
		<strong>Forge Studio</strong>, the desktop app.
		<a href={resolve('/releases')}>Download Forge Studio</a>
	</p>
	<div class="panel col palette">
		<div class="panel-title"><span>Components</span>
			<select value={baseId} title="base component system"
				onchange={(e) => edit((d) => d.set('base', e.currentTarget.value))}>
				{#each bases as b (b.id)}<option value={b.id}>{b.name ?? b.id}</option>{/each}
			</select>
		</div>
		<input class="palette-search" type="search" bind:value={paletteQuery}
			placeholder="filter components…" aria-label="filter components" />
		<p class="hint">{canHaveChildren ? `Click to add inside ${key}` : 'Select a container to add children'}</p>
		<div class="list">
			{#each paletteGroups as lib (lib.id)}
				{#if lib.tag}<div class="lib">{lib.id}</div>{/if}
				{#each lib.groups as [group, els] (lib.id + group)}
					<details open={paletteQuery.trim() !== '' || (paletteOpen[lib.id + group] ?? true)}
						ontoggle={(e) => { if (paletteQuery.trim() === '') paletteOpen[lib.id + group] = e.currentTarget.open; }}>
						<summary>{group}</summary>
						<div class="icon-grid">
							{#each els as [name, el] (lib.tag + name)}
								{@const icon = el.icon && iconNames.includes(el.icon) ? el.icon : 'component'}
								<button class="item" class:icon={iconNames.length > 0}
									disabled={!canHaveChildren} draggable="true" aria-label="{lib.tag}{name}"
									title="{lib.tag}{name}{el.summary ? ` — ${el.summary}` : ''}"
									ondragstart={(e) => e.dataTransfer?.setData('forge-element', lib.tag + name)}
									onclick={() => edit((d) => F.addChild(d, selected, lib.tag + name))}>
									{#if iconNames.length}<img src={canvasAsset(`icons/${icon}.svg`)} alt="" />{:else}{lib.tag}{name}{/if}
								</button>
							{/each}
						</div>
					</details>
				{/each}
			{/each}
		</div>
	</div>

	<div class="panel col">
		<div class="panel-title"><span>Tree</span>
			<span class="tools">
				<button disabled={!undoStack.length} onclick={undo} title="Undo (Ctrl+Z)">↩</button>
				<button disabled={!redoStack.length} onclick={redo} title="Redo (Ctrl+Y)">↪</button>
				<button disabled={!selected.length} onclick={() => edit((d) => { if (F.moveNode(d, selected, -1)) selected = [...selected.slice(0, -1), selected.at(-1)! - 1]; })}>↑</button>
				<button disabled={!selected.length} onclick={() => edit((d) => { if (F.moveNode(d, selected, 1)) selected = [...selected.slice(0, -1), selected.at(-1)! + 1]; })}>↓</button>
				<button disabled={!selected.length} onclick={() => { edit((d) => F.removeNode(d, selected)); selected = selected.slice(0, -1); }}>Delete</button>
			</span>
		</div>
		{#if root}<ul class="tree">{@render branch(root)}</ul>{:else}<p class="hint">Fix the YAML to see the tree.</p>{/if}
		<div class="panel-title"><span>Inspector</span><span>{key ?? ''}</span></div>
		<div class="inspector">
			{#if node && key && def}
				{#if def.summary}<p class="hint">{def.summary}</p>{/if}
				{#each Object.entries(def.props ?? {}) as [name, p] (name)}
					{@const type = propType(p)}
					{@const isContent = def.content === name}
					{@const field = isContent ? key : name}
					<label>
						<span>{name}{#if isContent}<em> (content)</em>{/if}</span>
						{#if type === 'bool'}
							<input type="checkbox" checked={F.getText(node, field) === 'true'}
								onchange={(e) => edit((d) => F.setBool(at(d), field, e.currentTarget.checked, false))} />
						{:else if type === 'enum' && typeof p !== 'string'}
							<select value={F.getText(node, field) || String(p.default ?? '')}
								onchange={(e) => edit((d) => F.setText(at(d), field, e.currentTarget.value === String(p.default) ? '' : e.currentTarget.value, isContent))}>
								{#each p.values ?? [] as v (v)}<option>{v}</option>{/each}
							</select>
						{:else if type === 'icon'}
							<span class="icon-field">
								<input list="forge-icon-names" value={F.getText(node, field)} placeholder="icon name"
									onchange={(e) => edit((d) => F.setText(at(d), field, e.currentTarget.value, isContent))} />
								{#if iconNames.includes(F.getText(node, field))}
									<img class="icon-preview" src={canvasAsset(`icons/${F.getText(node, field)}.svg`)} alt="" />
								{/if}
							</span>
						{:else}
							<input value={F.getText(node, field)} placeholder={type}
								onchange={(e) => edit((d) => F.setText(at(d), field, e.currentTarget.value, isContent))} />
						{/if}
					</label>
				{/each}
			{:else}
				<p class="hint">Select an element in the tree.</p>
			{/if}
		</div>
	</div>

	<div class="panel col">
		<div class="panel-title"><span>Canvas — {baseId}</span><span>{hooks.at(-1) ? `hook: ${hooks.at(-1)}` : ''}</span></div>
		{#if baseId === 'ratatui'}
			<TuiCanvas {yaml} {bindings} height="calc(100vh - 430px)" ondiagnostics={(d) => (diagnostics = d)} />
		{:else if baseDef?.wasm}
			<Canvas {yaml} base={baseId} {bindings} {dark} {themeJson} height="calc(100vh - 430px)" ondiagnostics={(d) => (diagnostics = d)}
				onhook={(c) => (hooks = [...hooks.slice(-4), c])} onstate={(s) => (liveState = s)} />
		{:else}
			<div class="desktop-only">
				<p>Desktop preview only — the {baseDef?.name ?? baseId} base has no WASM canvas.</p>
				{#if baseDef?.wasm_note}<p class="muted">{baseDef.wasm_note}</p>{/if}
				<p class="muted">Run it natively: <code>forge preview path/to/doc.forge.yaml</code></p>
			</div>
		{/if}
		{#if showThemeEditor}
			<div class="panel-title"><span>theme editor</span><button class="btn small" onclick={applyThemeDraft}>Apply</button></div>
			<textarea class="state theme" bind:value={themeDraft} spellcheck="false"></textarea>
			{#if themeError}<div class="err">{themeError}</div>{/if}
		{/if}
		<Diagnostics {diagnostics} />
		<div class="hooks">
			{#each hooks as h, i (i)}<div>hook fired: <code>{h}</code></div>{:else}<div class="muted">Click a bound widget — hooks fire here.</div>{/each}
		</div>
		<div class="panel-title"><span>live state</span></div>
		<pre class="live">{JSON.stringify(liveState, null, 2)}</pre>
	</div>

	<div class="panel col">
		<div class="panel-title"><span>doc.forge.yaml</span>
			<span class="tools">
				<select title="load an example" value={exIndex} onchange={(e) => loadExample(+e.currentTarget.value)}>
					<option value="-1">Examples…</option>
					{#each entryGroups as g (g.label)}
						<optgroup label={g.label}>
							{#each g.items as { e, i } (i)}<option value={i}>{e.title}</option>{/each}
						</optgroup>
					{/each}
				</select>
				<button onclick={reset} title="Reset to the default document">Reset</button>
				<button onclick={() => (dark = !dark)} title="Preview theme">{dark ? 'Dark' : 'Light'}</button>
				<select title="canvas theme" value={themePick} onchange={(e) => pickTheme(e.currentTarget.value)}>
					<option value="">Default theme</option>
					{#each themeVariants as t (t.fi + ':' + t.vi)}<option value={t.fi + ':' + t.vi}>{t.label}</option>{/each}
					{#if themeJsonCustom || themePick === 'custom'}<option value="custom">Custom theme</option>{/if}
				</select>
				<button onclick={openThemeEditor} title="Edit the canvas theme">Theme…</button>
				<button onclick={() => fileInput.click()} title="Open .forge.yaml or .json">Open</button>
				<button onclick={download} title="Download .forge.yaml (Ctrl+S)">Save</button>
				<button onclick={exportJson} title="Download JSON model">JSON</button>
				<button onclick={share} title="Copy a share link">{copied ? 'Copied' : 'Share'}</button>
			</span>
		</div>
		<input bind:this={fileInput} type="file" accept=".yaml,.yml,.json,.forge.yaml" hidden onchange={openFile} />
		<YamlEditor bind:value={yaml} height="calc(100vh - 400px)" />
		<div class="panel-title"><span>view state (JSON)</span><button class="btn small" onclick={applyState}>Apply</button></div>
		<textarea class="state" bind:value={stateText} spellcheck="false"></textarea>
		{#if stateError}<div class="err">{stateError}</div>{/if}
	</div>
</div>

{#if iconNames.length}
	<datalist id="forge-icon-names">
		{#each iconNames as n (n)}<option value={n}></option>{/each}
	</datalist>
{/if}

<style>
	.editor { display: grid; grid-template-columns: 170px 280px 1fr 1fr; gap: 10px; padding: 12px; }
	.parity-note { grid-column: 1 / -1; margin: 0 0 4px; padding: 8px 12px; border: 1px solid var(--border); border-radius: 8px; background: var(--panel); color: var(--muted); font-size: 13px; line-height: 1.5; }
	.parity-note strong { color: var(--fg); }
	.parity-note a { color: var(--accent-2); margin-left: 6px; white-space: nowrap; }
	.col { display: flex; flex-direction: column; min-width: 0; }
	.hint { color: var(--muted); font-size: 12px; margin: 8px 12px; }
	.palette-search { margin: 4px 12px 0; }
	.desktop-only { flex: 1; display: grid; place-items: center; color: var(--muted); font-size: 13px; padding: 24px; text-align: center; }
	.list { display: flex; flex-direction: column; overflow: auto; }
	.lib { color: var(--muted); font-size: 11px; margin: 8px 12px 2px; text-transform: uppercase; letter-spacing: 0.05em; }
	.item { text-align: left; background: none; border: 0; color: var(--fg); padding: 5px 12px; font: 13px var(--mono); cursor: pointer; }
	.item:hover:not(:disabled) { background: var(--panel-2); color: var(--accent-2); }
	.item:disabled { color: #52525b; cursor: default; }
	.icon-grid { display: flex; flex-wrap: wrap; gap: 4px; padding: 4px 8px 6px; }
	.item.icon { width: 28px; height: 28px; padding: 0; display: grid; place-items: center; border-radius: 6px; }
	.item.icon img { width: 16px; height: 16px; filter: invert(1); pointer-events: none; }
	.item.icon:disabled img { opacity: 0.35; }
	.tools button { background: var(--panel-2); color: var(--fg); border: 1px solid var(--border); border-radius: 4px; font-size: 12px; cursor: pointer; }
	.tools button:disabled { opacity: 0.4; }
	ul { list-style: none; margin: 0; padding-left: 14px; }
	.tree { padding: 8px; max-height: 38vh; overflow: auto; }
	.node { background: none; border: 0; color: var(--muted); font: 13px var(--mono); cursor: pointer; padding: 2px 6px; border-radius: 4px; }
	.node.sel { background: var(--accent); color: #111; }
	.inspector { padding: 4px 12px 12px; overflow: auto; flex: 1; }
	label { display: grid; grid-template-columns: 100px 1fr; align-items: center; gap: 8px; margin: 6px 0; font-size: 13px; }
	label em { color: var(--muted); font-style: normal; font-size: 11px; }
	input:not([type='checkbox']), select { background: var(--panel-2); color: var(--fg); border: 1px solid var(--border); border-radius: 6px; padding: 4px 6px; font: 13px var(--mono); min-width: 0; }
	.icon-field { display: flex; align-items: center; gap: 8px; min-width: 0; }
	.icon-field input { flex: 1; }
	.icon-preview { width: 18px; height: 18px; flex: none; filter: invert(1); }
	input[type='checkbox'] { justify-self: start; }
	details > summary { color: var(--muted); font-size: 11px; text-transform: uppercase; letter-spacing: 0.05em; cursor: pointer; padding: 6px 12px 2px; user-select: none; }
	details[open] > summary { color: var(--fg); }
	.hooks { padding: 8px 12px; font-size: 13px; max-height: 120px; overflow: auto; border-top: 1px solid var(--border); }
	.muted { color: var(--muted); }
	pre.live { margin: 0; border: 0; border-radius: 0; max-height: 140px; overflow: auto; }
	textarea.state { background: var(--panel); color: var(--fg); border: 0; font: 13px var(--mono); padding: 12px; min-height: 120px; resize: vertical; outline: none; }
	.err { color: var(--danger); font-size: 13px; padding: 4px 12px; }
	.btn.small { padding: 4px 10px; font-size: 13px; }
	@media (max-width: 1200px) { .editor { grid-template-columns: 1fr 1fr; } }
</style>
