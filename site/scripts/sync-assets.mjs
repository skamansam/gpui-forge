// Copies docs/assets/** into static/docs-assets/ so markdown image links
// (`../assets/…`) resolve on the site. Docs keep repo-relative paths for
// GitHub. The site serves the same files under /docs-assets/.
import { cpSync, existsSync, rmSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const src = join(here, '../../docs/assets');
const out = join(here, '../static/docs-assets');

rmSync(out, { recursive: true, force: true });
if (existsSync(src)) {
	cpSync(src, out, { recursive: true });
	console.log(`docs-assets: synced ${src} -> ${out}`);
} else {
	console.log('docs-assets: no docs/assets yet, skipped');
}
