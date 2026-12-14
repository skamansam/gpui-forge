// Live demos embedded in tutorial pages. The slug keys match the image
// basenames under docs/assets/tutorials/. docs.ts wraps each image in a
// `data-demo` placeholder and the doc page mounts a Canvas over it.
// `state` seeds bindings so each demo opens at the stage its lesson
// reaches: doc and recent lists populated, view tabs mid-switch.
import gpuiKitShowcase from '../../../examples/showcases/gpui-kit-showcase.forge.yaml?raw';
import termStream from '../../../examples/demos/term-stream.forge.yaml?raw';
import markdownApp from '../../../examples/tutorials/markdown-app.forge.yaml?raw';
import stateAndBindings from '../../../examples/tutorials/state-and-bindings.forge.yaml?raw';
import libraryImports from '../../../examples/tutorials/library-imports.forge.yaml?raw';
import loops from '../../../examples/tutorials/loops.forge.yaml?raw';
import conditionals from '../../../examples/tutorials/conditionals.forge.yaml?raw';
import namedAreas from '../../../examples/tutorials/named-areas.forge.yaml?raw';
import customElements from '../../../examples/tutorials/custom-elements.forge.yaml?raw';
import capstone from '../../../examples/tutorials/capstone.forge.yaml?raw';

export type Demo = {
	yaml: string;
	/** Seed state merged into the document's bindings on load. */
	state: Record<string, unknown>;
	height?: string;
	/** Canned ANSI frames replayed into a `mode: stream` pane after mount. */
	term?: { id: string; frames: string[]; cols?: number; rows?: number; interval?: number };
};

const NOTE = '# Ideas\n\n- [ ] ship the tutorial demos\n- [x] learn `for:`\n\nThe **preview** follows every keystroke.';
const RECENT = ['notes/ideas.md', 'notes/todo.md', 'notes/capstone-outline.md'];

export const demos: Record<string, Demo> = {
	// The gallery the "try it in the browser" section links to.
	'getting-started': { yaml: gpuiKitShowcase, state: {}, height: '520px' },
	'markdown-app': {
		yaml: markdownApp,
		state: { file: 'notes/ideas.md', doc: NOTE }
	},
	'state-and-bindings': {
		yaml: stateAndBindings,
		state: {
			file: 'notes/ideas.md',
			doc: NOTE,
			draft: 'ideas.md',
			view: 2,
			prefs: { font_size: 'base', autosave: false }
		}
	},
	'library-imports': {
		yaml: libraryImports,
		state: {
			file: 'notes/ideas.md',
			doc: NOTE,
			draft: 'ideas.md',
			view: 2,
			prefs: { font_size: 'base', autosave: true },
			formula: 'e^{i\\pi} + 1 = 0'
		}
	},
	loops: {
		yaml: loops,
		state: {
			file: 'notes/ideas.md',
			doc: NOTE,
			draft: 'ideas.md',
			view: 2,
			prefs: { font_size: 'base', autosave: true },
			formula: 'e^{i\\pi} + 1 = 0',
			app: { recent: RECENT, recent_sel: 0 }
		}
	},
	// No file open — the `else:` branch and the Empty state are the lesson.
	conditionals: {
		yaml: conditionals,
		state: {
			draft: '',
			view: 0,
			prefs: { font_size: 'base', autosave: false },
			app: { recent: RECENT, recent_sel: 0 }
		}
	},
	'named-areas': {
		yaml: namedAreas,
		state: {
			file: 'notes/ideas.md',
			doc: NOTE,
			draft: 'ideas.md',
			view: 2,
			prefs: { font_size: 'base', autosave: true },
			formula: 'e^{i\\pi} + 1 = 0',
			app: { recent: RECENT, recent_sel: 0 }
		}
	},
	'custom-elements': {
		yaml: customElements,
		state: {
			file: 'notes/ideas.md',
			doc: NOTE,
			draft: 'ideas.md',
			view: 2,
			prefs: { font_size: 'base', autosave: true },
			formula: 'e^{i\\pi} + 1 = 0',
			app: { recent: RECENT, recent_sel: 0 },
			icon: 'notebook-pen',
			icon_q: ''
		}
	},
	capstone: {
		yaml: capstone,
		state: {
			file: 'notes/ideas.md',
			doc: NOTE,
			draft: 'ideas.md',
			view: 2,
			prefs: { font_size: 'base', autosave: true },
			formula: 'e^{i\\pi} + 1 = 0',
			app: { recent: RECENT, recent_sel: 0 },
			icon: 'notebook-pen',
			icon_q: ''
		}
	},
	'term-stream': { yaml: termStream, state: {}, height: '420px', term: { id: 'term-demo', frames: termSession() } }
};

// Canned terminal session for the `term-stream` demo — full-screen ANSI
// rewrites of the shape a ratatui CrosstermBackend emits. Six frames show
// a build finishing: spinner, progress bar, colors, box drawing.
function termSession(): string[] {
	const T = '\u001b[';
	const SPIN = ['⠋', '⠙', '⠹', '⠸'];
	const bar = (n: number) => `[${'█'.repeat(n)}${'░'.repeat(20 - n)}]`;
	const screen = (rows: string[]) =>
		`${T}2J${T}H` +
		[
			`${T}1m╭─ forge build ── wasm32 ───────────────────╮${T}0m`,
			...rows,
			`${T}1m╰─────────────────────────────────────────────╯${T}0m`
		].join('\r\n');

	const frames = [5, 9, 13, 16, 20].map((n, i) =>
		screen([
			`  ${T}32m✓${T}0m resolve       42 crates`,
			`  ${T}36m${SPIN[i % SPIN.length]}${T}0m compile       forge-term`,
			`  ${T}2m◌${T}0m link          canvas-bundle`,
			'',
			`  ${T}36m${bar(n)}${T}0m ${T}1m${n * 5}%${T}0m`
		])
	);

	frames.push(
		screen([
			`  ${T}32m✓${T}0m resolve       42 crates`,
			`  ${T}32m✓${T}0m compile       forge-term`,
			`  ${T}32m✓${T}0m link          canvas-bundle`,
			'',
			`  ${T}1mFinished${T}0m \`web\` profile in ${T}33m1.27s${T}0m`,
			'',
			`${T}32m~/demo${T}0m $ `
		])
	);
	return frames;
}
