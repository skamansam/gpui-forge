// Live demos embedded in tutorial pages. The slug keys match the image
// basenames under docs/assets/tutorials/ — docs.ts wraps each of those
// images in a `data-demo` placeholder and the doc page mounts a Canvas
// over it. `state` seeds bindings so each demo opens at the stage its
// lesson reaches: doc and recent lists populated, view tabs mid-switch.
import gpuiKitShowcase from '../../../examples/showcases/gpui-kit-showcase.forge.yaml?raw';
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
	}
};
