// Copies okf/** into static/okf/ so the site serves the repo's OKF knowledge
// bundle verbatim at /okf/. The bundle in the repo root is canonical. The site
// output is a generated artifact and stays gitignored.
import { cpSync, existsSync, rmSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const src = join(here, '../../okf');
const out = join(here, '../static/okf');

rmSync(out, { recursive: true, force: true });
if (existsSync(src)) {
	cpSync(src, out, { recursive: true });
	console.log(`okf: synced ${src} -> ${out}`);
} else {
	console.log('okf: no okf/ yet, skipped');
}
