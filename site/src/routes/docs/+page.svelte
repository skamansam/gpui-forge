<script lang="ts">
	import { resolve } from '$app/paths';
	import { categories } from '#lib/docs.ts';

	// Per-quadrant landing copy: what the section is for and where it leads.
	const INFO: Record<string, { tag: string; desc: string; cta: string }> = {
		tutorials: {
			tag: 'Learn by doing',
			desc: 'Eight guided lessons build Inkpad, a markdown notes app. Each lesson adds one feature of the document format — state, library imports, loops, conditionals, named areas, and custom elements.',
			cta: 'Start the series'
		},
		'how-to': {
			tag: 'Get a task done',
			desc: 'Focused recipes for a specific job — validate documents in your editor, write adapters for your own widgets, and drive Studio projects, previews, and themes.',
			cta: 'Browse the guides'
		},
		reference: {
			tag: 'Look it up',
			desc: 'The exact facts of the format — document anatomy, the style and layout model, element catalogs, built-in widgets, the forge CLI, and forge.toml.',
			cta: 'Open the reference'
		},
		explanation: {
			tag: 'Understand why',
			desc: 'Background on the design — how Studio renders documents, how the preview hosts and the web canvas work, and which pieces run where.',
			cta: 'Read the background'
		}
	};

	const info = (id: string, fallback: string) =>
		INFO[id] ?? { tag: '', desc: fallback, cta: 'Explore' };
</script>

<svelte:head><title>Docs — GPUI Forge</title></svelte:head>

<div class="index">
	<header class="hero">
		<h1>Documentation</h1>
		<p class="lede">
			GPUI Forge is a declarative layer over GPUI: one <code>.forge.yaml</code> document drives the
			web playground, Forge Studio, the preview hosts, and the compiler.
		</p>
		<p class="sub">
			New here? Start with
			<a href={resolve('/docs/[slug]', { slug: 'getting-started' })}>Getting started</a> — it walks
			you through a working document in a few minutes.
		</p>
	</header>

	<div class="grid">
		{#each categories as cat (cat.id)}
			{@const i = info(cat.id, cat.blurb)}
			<a class="card" href={resolve('/docs/[slug]', { slug: cat.docs[0].slug })}>
				<div class="top">
					<span class="tag">{i.tag}</span>
					<span class="count">{cat.docs.length} {cat.id === 'tutorials' ? 'lessons' : 'pages'}</span>
				</div>
				<h2>{cat.title}</h2>
				<p class="desc">{i.desc}</p>
				<span class="cta">{i.cta} <span class="arrow">→</span></span>
			</a>
		{/each}
	</div>

	<footer class="note">
		While I have been doing software development since the 1990s, I lack the time necessary to put
		forth my ideas into reality, so I have enlisted the help of
		<a href="https://devin.ai">Devin</a> and vibecoded this app into existence. If you notice
		anything wrong or see any bugs, please use the
		<a href="https://github.com/skamansam/gpui-forge/issues">gpui-forge GitHub issue reporting</a>
		to do so and I will attend to it as soon as I can. Thank you — I hope this app helps you in some
		small way.
	</footer>
</div>

<style>
	.index { max-width: 860px; margin: 0 auto; padding: 48px 24px 80px; }
	.hero { margin-bottom: 36px; }
	h1 { margin-bottom: 12px; }
	.lede { color: var(--muted); font-size: 17px; line-height: 1.6; margin-bottom: 10px; }
	.sub { color: var(--muted); font-size: 14px; }
	.sub a { color: var(--accent-2); font-weight: 500; }
	.sub a:hover { text-decoration: underline; }

	.grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 16px; }
	.card {
		display: flex;
		flex-direction: column;
		background: var(--panel);
		border: 1px solid var(--border);
		border-radius: 14px;
		padding: 20px 22px;
		text-decoration: none;
		color: inherit;
		transition: border-color 0.15s ease, transform 0.15s ease;
	}
	.card:hover {
		border-color: var(--accent);
		transform: translateY(-2px);
	}
	.top {
		display: flex;
		justify-content: space-between;
		align-items: center;
		margin-bottom: 14px;
	}
	.tag {
		font-size: 11px;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.08em;
		color: var(--accent);
	}
	.count {
		font-size: 11px;
		color: var(--muted);
		border: 1px solid var(--border);
		border-radius: 999px;
		padding: 2px 9px;
	}
	.card h2 { font-size: 18px; margin: 0 0 8px; }
	.desc {
		color: var(--muted);
		font-size: 14px;
		line-height: 1.55;
		margin: 0;
		flex-grow: 1;
	}
	.cta {
		margin-top: 18px;
		color: var(--accent-2);
		font-size: 14px;
		font-weight: 600;
	}
	.arrow { display: inline-block; transition: transform 0.15s ease; }
	.card:hover .arrow { transform: translateX(3px); }

	.note { margin-top: 44px; padding-top: 16px; border-top: 1px solid var(--border); color: var(--muted); font-size: 13px; line-height: 1.6; font-style: italic; }

	@media (max-width: 640px) {
		.index { padding: 28px 20px 64px; }
		.grid { grid-template-columns: 1fr; }
	}
</style>
