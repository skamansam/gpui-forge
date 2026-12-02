<script lang="ts">
	import { marked } from 'marked';

	type Asset = { name: string; browser_download_url: string; size: number };
	type Release = {
		tag_name: string;
		name: string;
		body: string;
		assets: Asset[];
		published_at: string;
		prerelease: boolean;
	};

	let releases = $state<Release[]>([]);
	let error = $state('');

	if (typeof fetch !== 'undefined') {
		fetch('https://api.github.com/repos/skamansam/gpui-forge/releases?per_page=20')
			.then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
			.then((r) => (releases = r))
			.catch(() => (error = 'Could not load releases from GitHub.'));
	}

	const stable = $derived(releases.filter((r) => !r.prerelease));
	const latest = $derived(stable[0]);
	const past = $derived(releases.filter((r) => r !== latest));

	// OS detection — userAgentData is the modern source, navigator.platform
	// the fallback. Linux is the default when neither names a winner.
	type OsId = 'windows' | 'macos' | 'linux';
	const osId: OsId = (() => {
		const p = (navigator as { userAgentData?: { platform?: string } }).userAgentData?.platform ??
			navigator.platform ??
			'';
		const s = p.toLowerCase();
		if (s.includes('win')) return 'windows';
		if (s.includes('mac')) return 'macos';
		return 'linux';
	})();

	const OS_LABEL: Record<OsId, string> = { windows: 'Windows', macos: 'macOS', linux: 'Linux' };

	const osOf = (name: string): OsId =>
		name.includes('windows') ? 'windows' : name.includes('macos') ? 'macos' : 'linux';

	const isArch = (name: string) =>
		name.includes('aarch64') || name.includes('arm64') ? 'arm' : 'x86';

	// The friendliest file per OS — installers first, archives as the
	// fallback link. macOS defaults to Apple Silicon, Linux to .deb.
	function bestAsset(os: OsId, assets: Asset[]): Asset | undefined {
		const mine = assets.filter((a) => osOf(a.name) === os);
		if (os === 'windows')
			return mine.find((a) => a.name.endsWith('.exe')) ?? mine[0];
		if (os === 'macos')
			return (
				mine.find((a) => a.name.endsWith('.dmg') && isArch(a.name) === 'arm') ??
				mine.find((a) => a.name.endsWith('.dmg')) ??
				mine[0]
			);
		return (
			mine.find((a) => a.name.endsWith('.deb') && isArch(a.name) === 'x86') ??
			mine.find((a) => a.name.endsWith('.deb')) ??
			mine[0]
		);
	}

	const kind = (name: string) =>
		name.endsWith('.exe')
			? 'installer'
			: name.endsWith('.dmg')
				? 'disk image'
				: name.endsWith('.deb')
					? 'deb'
					: name.endsWith('.rpm')
						? 'rpm'
						: name.endsWith('.zip')
							? 'zip'
							: 'archive';

	const mb = (n: number) => `${(n / 1e6).toFixed(1)} MB`;
	const date = (iso: string) => iso.slice(0, 10);
	const notes = (body: string) => marked.parse(body || '_No notes._', { async: false });

	const heroAsset = $derived(latest ? bestAsset(osId, latest.assets) : undefined);
	const heroAlts = $derived(
		latest && heroAsset ? latest.assets.filter((a) => a !== heroAsset && osOf(a.name) === osId) : []
	);
	const otherOses = $derived(
		latest ? (['windows', 'macos', 'linux'] as OsId[]).filter((o) => o !== osId) : []
	);
</script>

<svelte:head><title>Releases — GPUI Forge</title></svelte:head>

<main>
	{#if error}<p class="err">{error}</p>{/if}

	{#if latest}
		<section class="hero panel">
			<div class="panel-title"><span>latest release</span><span>{date(latest.published_at)}</span></div>
			<div class="hero-body">
				<h1>{latest.name || latest.tag_name}</h1>
				{#if heroAsset}
					<div class="dl">
						<a class="btn primary big" href={heroAsset.browser_download_url}>
							Download for {OS_LABEL[osId]}
						</a>
						<div class="dl-meta">
							<code>{heroAsset.name}</code>
							<span class="hint">{kind(heroAsset.name)} · {mb(heroAsset.size)}</span>
						</div>
					</div>
					{#if heroAlts.length}
						<p class="hint alts">
							Other {OS_LABEL[osId]} formats:
							{#each heroAlts as a, i (a.name)}<a href={a.browser_download_url}>{a.name}</a
								>{#if i < heroAlts.length - 1}, {/if}{/each}
						</p>
					{/if}
				{/if}
				<article class="notes">{@html notes(latest.body)}</article>

				<div class="os-grid">
					{#each otherOses as os (os)}
						{@const mine = latest.assets.filter((a) => osOf(a.name) === os)}
						{#if mine.length}
							<div class="os-box">
								<h3>{OS_LABEL[os]}</h3>
								<ul>
									{#each mine as a (a.name)}
										<li>
											<a href={a.browser_download_url}>{a.name}</a>
											<span class="hint">{kind(a.name)} · {mb(a.size)}</span>
										</li>
									{/each}
								</ul>
							</div>
						{/if}
					{/each}
				</div>
				{#if latest.assets.length}
					<details class="all">
						<summary>All files</summary>
						<ul>
							{#each latest.assets as a (a.name)}
								<li>
									<a href={a.browser_download_url}>{a.name}</a>
									<span class="hint">{OS_LABEL[osOf(a.name)]} · {kind(a.name)} · {mb(a.size)}</span>
								</li>
							{/each}
						</ul>
					</details>
				{/if}
			</div>
		</section>
	{:else if !error}
		<p class="hint">Loading…</p>
	{/if}

	{#if past.length}
		<h2 class="past-title">Past releases</h2>
		{#each past as r (r.tag_name)}
			<section class="rel">
				<h3>
					{r.name || r.tag_name}
					{#if r.prerelease}<span class="badge">preview</span>{/if}
					<span class="hint">{date(r.published_at)}</span>
				</h3>
				{#if r.body}<article class="notes small">{@html notes(r.body)}</article>{/if}
				{#if r.assets.length}
					<ul class="assets">
						{#each r.assets as a (a.name)}
							<li>
								<a href={a.browser_download_url}>{a.name}</a>
								<span class="hint">{OS_LABEL[osOf(a.name)]} · {mb(a.size)}</span>
							</li>
						{/each}
					</ul>
				{:else}
					<p class="hint">No binaries yet.</p>
				{/if}
			</section>
		{/each}
	{/if}
</main>

<style>
	main { max-width: 860px; margin: 0 auto; padding: 32px 16px; }
	.hint { color: var(--muted); font-size: 13px; font-weight: 400; }
	.err { color: var(--danger); }

	.hero-body { padding: 20px 24px 24px; }
	.hero h1 { margin: 0 0 16px; font-size: 28px; }

	.dl { display: flex; align-items: center; gap: 14px; flex-wrap: wrap; }
	.btn.big { padding: 12px 22px; font-size: 16px; font-weight: 600; }
	.dl-meta { display: flex; flex-direction: column; gap: 2px; }
	.alts { margin: 8px 0 0; }

	.notes { margin: 18px 0 8px; }
	.notes.small { margin: 4px 0 8px; font-size: 14px; color: var(--muted); }
	.notes :global(h2) { font-size: 15px; margin: 0 0 8px; }
	.notes :global(ul) { padding-left: 20px; margin: 0; }
	.notes :global(li) { margin: 2px 0; }
	.notes :global(a) { color: var(--accent-2); }

	.os-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 12px; margin: 20px 0 8px; }
	.os-box { background: var(--panel-2); border: 1px solid var(--border); border-radius: 8px; padding: 12px 14px; }
	.os-box h3 { margin: 0 0 8px; font-size: 14px; }
	.os-box ul, .all ul, .assets { list-style: none; padding: 0; margin: 0; }
	.os-box li, .all li, .assets li { display: flex; justify-content: space-between; gap: 10px; padding: 3px 0; font-size: 13px; }
	.os-box li a { overflow-wrap: anywhere; }

	.all { margin-top: 10px; }
	.all summary { cursor: pointer; color: var(--accent-2); font-size: 14px; }
	.all ul { margin-top: 8px; }

	.past-title { margin: 36px 0 4px; font-size: 18px; color: var(--muted); }
	.rel { border-top: 1px solid var(--border); padding: 14px 0; }
	.rel h3 { margin: 0 0 4px; font-size: 16px; display: flex; align-items: baseline; gap: 10px; flex-wrap: wrap; }
	.badge { font-size: 11px; text-transform: uppercase; letter-spacing: 0.05em; color: var(--accent-2); border: 1px solid var(--accent-2); border-radius: 4px; padding: 1px 6px; }
	.assets li a { overflow-wrap: anywhere; }
</style>
