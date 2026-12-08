# Guides

* [Documentation layout](docs-layout.md) - Docs follow the Diataxis quadrants. Directory names are sidebar categories, file names are page slugs, and internal notes stay unpublished.
* [The prose gate](prose-gate.md) - All new or changed prose follows ASD-STE100 rules. A mechanical lint enforces them on every touched Markdown file.
* [The owner's voice](voice.md) - Write prose the way the owner writes their blog. Direct, first person and concrete, inside the STE limits.
* [Releases](releases.md) - Semver tags cut releases through three workflows. A tag never re-points at a new commit.
* [Verification commands](verification.md) - The gates a change must pass. The pre-push hook runs the same checks CI does, so a green push means green CI.
