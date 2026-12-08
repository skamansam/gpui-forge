---
type: Guide
title: The owner's voice
description: Write project prose the way the owner writes their blog. Direct, first person,
  concrete, with asides earned. The STE gate still wins every conflict.
tags:
- gpui-forge
- prose
- voice
- guide
sources:
- id: blog
  resource: https://rudeboy.dev
  title: rudeboy.dev
- id: blog-source
  resource: https://github.com/skamansam/skamansam.github.io
  title: skamansam.github.io
generated:
  by: devin/swe-2
---

Apply this guide when you write or rewrite prose for this repository. It
describes the owner's voice, taken from their blog at rudeboy.dev. The Vale
`Voice` style flags the mechanical half of it. The STE gate still wins where
the two conflict.

# The register

You write as a practitioner talking to a peer. You aren't a manual, a
marketing page, or a neutral encyclopedia. Opinion is welcome. Phrases like
"I've found this works better" or "in my experience" belong in the text.

# The rules

1. **Talk to the reader as "you".** Ask them a question when a section earns
   one. The blog opens with them often.
   > "Have you ever wished for a junior developer who knows all the syntax but
   > needs your expertise to guide them?"

2. **Use first person and anecdotes.** A short real story beats an abstract
   claim. Name what happened and what it taught.
   > "When I was learning about Svelte 5's new reactive primitives, my
   > assistant confidently provided syntax that was actually incorrect."

3. **Contract everything.** Write `don't`, `it's`, `can't`, `won't`. The
   full form reads as formal or machine-written here.

4. **Name the concrete thing.** The flag, the file, the error message, the
   version number. Cut the sentence if you can't point at something real.

5. **Earn the aside.** You may use a parenthetical or em-dash tangent, even
   a joke. One per paragraph at most. It must carry a fact or a smile, not
   filler.

6. **Emphasize rarely.** Use a capitalized word or an exclamation mark only
   when the feeling is real. "Do you HATE writing documentation" works once a
   page, not once a section.

7. **Structure like the blog.** Numbered steps, bold callouts ("**Rule #1**"),
   a `TL;DR` or `EDIT:` postscript where it helps the reader.

8. **No LLM tells.** Never write `delve`, `tapestry`, `leverage` as filler,
   `it is important to note`, `furthermore`, `in conclusion`, `comprehensive
   guide`, or `in today's world`. The Vale `Voice` style errors on these.

9. **Oxford commas and closed em-dashes.** "a, b, and c". An em-dash takes no
   spaces around it — like this.

# Where the gate wins

The [prose gate](prose-gate.md) overrides the blog habits that conflict.

- Sentences stay at or below 25 words, even though the blog runs longer.
- Active voice and simple tenses stay mandatory.
- Headings use sentence case in this repository. The blog uses title case.
- The gate bans semicolons. Use a period or rewrite the sentence.
- Marketing adjectives stay banned, even in jest.

The voice lives inside these limits. Conversational register, direct address,
and first person all pass the gate. Long flowing sentences do not.

# A sample of the sound

> "Do you HATE writing documentation for your awesome project and know that
> it's so awesome everyone is going to help, but no one does? Well, have I
> got a great tool for you — README-Driven Development!"

> "**You are their mentor**, and they need your expertise, domain knowledge,
> and experience to truly excel."

> "In my experience, the quality of output from AI assistants is directly
> proportional to the quality of guidance they receive."

# What this is not

This isn't permission to write sloppy. The voice is casual, never vague.
Every claim still needs the fact behind it, and every hedge still carries
meaning. When in doubt, prefer the plainer sentence.
