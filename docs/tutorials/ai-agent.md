# Special: build it with an AI agent

*A special section — delegation, not UI. An AI coding agent can write
the Rust hooks, build the app and set up the GitHub pipeline. This page
shows what it needs and how to drive it. This repo is itself set up this
way.*

## What an agent needs

An agent succeeds when it can see the rules and check its own work. Give
it three things:

- **The generated crate.** `forge skeleton` output is your code to
  keep — the agent edits `main.rs`, adds deps, writes hooks like any
  Rust project.
- **The conventions file.** `AGENTS.md` at the repo root names the prose
  gate, the release flow and the verification commands. Agents read it
  first — that is how this repo's agent-facing docs work.
- **A way to check.** `forge check` lints the document, `cargo
  check` compiles the crate, and the headless harness tests documents
  without a window. An agent that can run the gate iterates until it
  passes.

## The prompt playbook

Delegate the programmer bits as discrete tasks:

- *"Implement the hooks."* Name the calls — `open_doc`, `save_doc`,
  `set_view` — and what each does to state and the filesystem. The agent
  writes the `set_hook` registrations.
- *"Build it."* `cargo run` for the dev loop, `forge build --release`
  for the binary.
- *"Set up CI."* Point at the previous page. Have the agent adapt the
  prek hooks, the granular `ci.yml` and the label-driven release
  pipeline to the project's name and matrix.
- *"Fix the failures."* Paste the red CI job. The same-command rule
  means the agent reproduces it locally.

## The guardrails that make it safe

An agent is only as good as the checks it must pass. This repo keeps the
agent honest with mechanical gates, and an app project should too:

- **The prose gate** — every `.md` the agent touches must pass the STE
  lint in full, enforced at commit and in CI.
- **Compile and test gates** — `cargo xtask check` plus the harness
  tests mean "works" is a command result, not a claim.
- **Kept-code boundaries** — the agent edits `app/`, never the runtime.
  The document stays the design surface.

## What you built

- **A delegatable project** — conventions, commands and boundaries an
  agent can follow unsupervised.
- **A prompt playbook** — hooks, builds, CI and fixes as discrete tasks.
- **Guardrails** — gates that turn "the agent says it works" into green
  checkmarks.

## Where next

[The Forge YAML reference](../reference/forge-yaml.md) for the full
syntax, and [the CLI](../reference/forge-cli.md) for the rest of
`build`, `package` and `schema`.
