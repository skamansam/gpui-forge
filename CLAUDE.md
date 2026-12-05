
## Skill routing

When the user's request matches an available skill, invoke it via the Skill tool. Route only to skills in the session's available-skills list. Answer directly for quick questions or small scoped edits.

Key routing rules:
- Product ideas or brainstorming → invoke /office-hours
- Strategy or scope → invoke /plan-ceo-review
- Architecture → invoke /plan-eng-review
- Design system or plan review → invoke /design-consultation or /plan-design-review
- Full review pipeline → invoke /autoplan
- Bugs or errors → fix them directly. Do one read-only check of the cause. Use a focused failing test first when the cause is unclear. Then fix it and run that test.
- QA or testing site behavior → invoke /qa or /qa-only
- Code review or diff check → invoke /review
- Visual polish → invoke /design-review
- Building UI → once it renders, invoke /design-review --build <preview url> (opt-in)
- Ship or deploy or PR → invoke /ship. Merge plus deploy happens when the user types /land-and-deploy.
- Save progress → invoke /context-save
- Resume context → invoke /context-restore
- Author a backlog-ready spec or issue → invoke /spec
