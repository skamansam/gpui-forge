---
name: blog-voice
description: Write or rewrite prose in the gpui-forge owner's voice, derived from their blog at rudeboy.dev. Use when drafting, editing, or reviewing any markdown docs, comments, commit messages, or PR text in this repository.
---

# Blog voice

Read `okf/guides/voice.md` in this repository and apply it to the prose you
write or review. It encodes the owner's voice: direct address, first person,
contractions, concrete details, earned asides, and no LLM tells.

The STE gate (`scripts/ste-lint.py`) wins every conflict — sentences stay at
or below 25 words, active voice, no semicolons, sentence-case headings.

The Vale `Voice` style flags the mechanical half: run `vale <file>` to check
a touched file.
