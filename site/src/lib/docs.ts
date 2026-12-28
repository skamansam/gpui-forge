import { marked } from 'marked';
import { markedHighlight } from 'marked-highlight';
import hljs from 'highlight.js/lib/core';
import yaml from 'highlight.js/lib/languages/yaml';
import bash from 'highlight.js/lib/languages/bash';
import rust from 'highlight.js/lib/languages/rust';
import ini from 'highlight.js/lib/languages/ini';
import json from 'highlight.js/lib/languages/json';
import plaintext from 'highlight.js/lib/languages/plaintext';

hljs.registerLanguage('yaml', yaml);
hljs.registerLanguage('bash', bash);
hljs.registerLanguage('rust', rust);
hljs.registerLanguage('ini', ini);
hljs.registerLanguage('json', json);
hljs.registerLanguage('plaintext', plaintext);

marked.use(
	markedHighlight({
		emptyLangClass: 'hljs',
		langPrefix: 'hljs language-',
		highlight(code, lang) {
			const language = hljs.getLanguage(lang) ? lang : 'plaintext';
			return hljs.highlight(code, { language }).value;
		}
	})
);
import { resolve } from '$app/paths';

// `docs/<category>/<slug>.md` — the directory is the sidebar category, the
// filename the page slug (unique across the whole tree, so URLs stay
// `/docs/<slug>` even as pages move between categories).
const files = import.meta.glob('../../../docs/**/*.md', {
	query: '?raw',
	import: 'default',
	eager: true
}) as Record<string, string>;

const REPO_DOCS = 'https://github.com/skamansam/gpui-forge/blob/main/docs/reference/';

// Categories follow the Diataxis quadrants: tutorials teach, how-tos solve a
// task, reference informs, explanation answers "why".
const CATEGORY_ORDER: [id: string, title: string, blurb: string][] = [
	['tutorials', 'Tutorials', 'Learn Forge by building — guided lessons from your first document to a full multi-library app.'],
	['how-to', 'How-to guides', 'Task-oriented recipes — validate documents in your editor, write adapters, drive Studio.'],
	['reference', 'Reference', 'The technical specs — document format, style model, catalogs, built-ins, CLI, manifest.'],
	['cheatsheet', 'Cheat sheets', 'Complete, working example files with every key commented — .forge.yaml, forge.toml and catalog manifests.'],
	['explanation', 'Explanation', 'Why Forge works the way it does — Studio internals, preview hosts, the web canvas.']
];

const CATEGORY_IDS = new Set(CATEGORY_ORDER.map(([id]) => id));

// Within a category, pages follow this reading order. Unlisted slugs sort last.
const PAGE_ORDER: Record<string, string[]> = {
	tutorials: [
		'getting-started',
		'markdown-app',
		'state-and-bindings',
		'library-imports',
		'loops',
		'conditionals',
		'named-areas',
		'custom-elements',
		'loose-ends',
		'programming',
		'capstone',
		'github',
		'ai-agent'
	],
	'how-to': [
		'yaml-validation',
		'adapters',
		'studio-editing',
		'studio-projects',
		'studio-themes',
		'keys-menus-windows',
		'playground'
	],
	reference: [
		'forge-yaml',
		'document-model',
		'style-layout',
		'state-inspector',
		'forge-elements',
		'catalog-manifest',
		'components',
		'ratatui-widgets',
		'adabraka-widgets',
		'forge-cli',
		'forge-toml'
	],
	cheatsheet: ['myApp.forge.yaml', 'my.project.toml', 'myWidgets.catalog.yaml', 'glossary'],
	explanation: ['studio', 'studio-preview', 'studio-tui', 'preview', 'web-examples']
};

export type TocEntry = { depth: number; text: string; id: string };

export type Doc = {
	slug: string;
	title: string;
	html: string;
	category: string;
	/** First paragraph after the title — the landing page's blurb. */
	blurb: string;
	/** h2/h3 outline for the "on this page" rail. */
	toc: TocEntry[];
};

// Slugs that publish as pages — an `.md` link only rewrites in-app when it
// names one. Anything else (ALL-COMPONENTS.md, notes/) falls through to the
// repository-URL rewrite.
const PUBLISHED_SLUGS = new Set(
	Object.keys(files)
		.filter((path) => CATEGORY_IDS.has(path.split('/').at(-2)!))
		.map((path) => path.split('/').pop()!.replace(/\.md$/, '')),
);

export const docs: Doc[] = Object.entries(files)
	// Only category directories publish — docs/notes/ and friends stay internal.
	.filter(([path]) => CATEGORY_IDS.has(path.split('/').at(-2)!))
	.map(([path, md]) => {
		const parts = path.split('/');
		const slug = parts.pop()!.replace(/\.md$/, '');
		const category = parts.pop()!;
		const title = md.match(/^# (.+)$/m)?.[1] ?? slug;
		// h2/h3 outline — heading text gets link/code markup stripped for display.
		const seen = new Map<string, number>();
		const toc = [...md.matchAll(/^(#{2,3})\s+(.+?)\s*$/gm)].map((m) => {
			const text = m[2]
				.replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
				.replace(/[`*_]/g, '');
			let id = text
				.toLowerCase()
				.replace(/[^\p{L}\p{N}]+/gu, '-')
				.replace(/^-|-$/g, '');
			const n = seen.get(id) ?? 0;
			seen.set(id, n + 1);
			if (n) id = `${id}-${n}`;
			return { depth: m[1].length, text, id };
		});
		let heading = 0;
		const html = (marked.parse(md, { async: false }) as string)
			.replace(/<h([23])>/g, (m) => {
				const t = toc[heading++];
				return t ? `<h${t.depth} id="${t.id}">` : m;
			})
			.replace(
			// Doc links stay in-app: `foo.md`, `./foo.md`, `../<category>/foo.md`.
			// Repo-root `.md` files keep their path for the repository-URL rewrite.
			/href="(?:\.\.?\/)*([a-zA-Z0-9_.-]+)\.md(#[^"]*)?"/g,
			(m, s, hash = '') =>
				PUBLISHED_SLUGS.has(s) ? `href="${resolve('/docs/[slug]', { slug: s })}${hash}"` : m
		).replace(
			// Other relative links point at files in the repository.
			/href="((?:\.\.?\/)[^"]*)"/g,
			(_, href) => `href="${new URL(href, REPO_DOCS).href}"`
		).replace(
			// `../assets/…` images sync into static/docs-assets/ at dev/build.
			/src="(?:\.\.?\/)*assets\/([^"]+)"/g,
			(_, p) => `src="/docs-assets/${p}"`
		).replace(
			// Tutorial screenshots upgrade to live canvas embeds — the img
			// stays inside the placeholder as the loading and no-JS fallback.
			/<p><img src="\/docs-assets\/tutorials\/([a-z-]+)\.png"([^>]*)><\/p>/g,
			(_, slug, rest) =>
				`<div class="live-demo" data-demo="${slug}"><img src="/docs-assets/tutorials/${slug}.png"${rest}></div>`
		);
		const blurb =
			md
				.split(/\n{2,}/)
				.map((p) => p.trim())
				.find((p) => p && !p.startsWith('#'))
				?.replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
				.replace(/[`*_]/g, '')
				.slice(0, 160) ?? '';
		return { slug, title, html, category, blurb, toc };
	})
	.sort((a, b) => order(a) - order(b));

export type Category = { id: string; title: string; blurb: string; docs: Doc[] };

export const categories: Category[] = CATEGORY_ORDER.map(([id, title, blurb]) => ({
	id,
	title,
	blurb,
	docs: docs.filter((d) => d.category === id)
})).filter((c) => c.docs.length);

function order(doc: Doc) {
	const cat = CATEGORY_ORDER.findIndex(([id]) => id === doc.category);
	const page = (PAGE_ORDER[doc.category] ?? []).indexOf(doc.slug);
	return cat * 100 + (page < 0 ? 99 : page);
}
