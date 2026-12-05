# gpui-forge knowledge bundle

An [Open Knowledge Format](https://okf.md/) v0.3 bundle: repo conventions and
facts as Markdown files with YAML frontmatter, one concept per file.

Agents read it for context a single `AGENTS.md` cannot hold. The site
publishes it verbatim — `site/scripts/sync-okf.mjs` copies it into
`site/static/okf/` at build time, so every file also serves at
`https://gpui-forge.rudeboy.dev/okf/`.

Validate after edits:

    python3 <okf-skill>/scripts/validate.py okf/
