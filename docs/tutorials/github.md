# Special: test and ship with GitHub

*A special section — infrastructure, not UI. This is how the gpui-forge
repo itself runs its tests and releases, adapted for an app project.
Skip it if you only prototype.*

You finish an app binary when anyone can download it. That takes three
layers: local hooks that catch problems early, CI that checks each push
and PR, and a release pipeline that builds the binaries. This repo runs
exactly that — these workflows are its own.

## What you'll need

- The built app from the [capstone](capstone.md).
- A GitHub repository for the project.
- [`prek`](https://prek.j178.dev) for the local hooks.

## Step 1: Catch problems before push

`prek install` wires two hook stages from `.pre-commit-config.yaml`:

- `pre-commit` — the fast gate. The STE prose lint checks every staged
  `.md` file, so a doc edit can never land dirty.
- `pre-push` — CI parity, fast mode. `scripts/ci-local.sh` runs
  workspace tests, schema freshness and base guards. `--full` adds the
  foreign hosts and the wasm canvas checks, which CI always covers.

Run everything without committing: `prek run --all-files`.

## Step 2: CI on every push and PR

`.github/workflows/ci.yml` fans out into small jobs — `lints` for
rustfmt, prose and the spec guard, `test` for the three-OS suite and the
xvfb smoke, `base-guards` for the feature matrix. Every job is cheap and
named, so a red check points at one problem.

Keep CI honest with two habits:

- The commit hook and CI run the **same commands**. Contributors see a
  failure locally before the remote does.
- Jobs stay granular. One failure names its layer — format, prose,
  tests — rather than one giant red box.

## Step 3: Cut releases from pull requests

This repo never pushes version bumps by hand. Three workflows share the
release pipeline:

- `bump-version.yml` fires when a PR merges. Its labels pick the bump —
  `bug` → patch, `enhancement`/`feature` → minor, `breaking` → major.
  The bump commit lands on main, then it dispatches Release.
- `release.yml` builds the five-OS binary matrix and publishes a GitHub
  Release. A `v*` tag push or a `mode: create` dispatch starts it.
  `mode: update` re-uploads assets to an existing release.
- `release-preview.yml` runs when a PR leaves draft, or on manual
  dispatch, and cuts a `v<base>-preview.<branch>.<n>` prerelease, so a
  ready branch produces a downloadable build.

One subtlety: a tag pushed by `GITHUB_TOKEN` never starts a workflow.
The bot paths dispatch `release.yml` instead, and the publish step
creates the tag at the built ref.

## Step 4: Ship the binary

`forge build --release` produces one binary per OS. The release
workflow archives each platform's artifact — AppImage or tarball on
Linux, a zip elsewhere — and attaches them to the release page.

Never re-point a tag at a new commit. Each fix ships under a fresh
version number, so users and package managers tell builds apart.

## What you built

- **Local hooks** — `prek` mirrors CI at commit and push time.
- **CI** — granular jobs on every push and PR.
- **A release pipeline** — PR labels pick the semver bump, workflows
  build five platforms and publish the binaries.

## Where next

The next page hands all of this — the hooks, the wiring, the workflows —
to [an AI agent](ai-agent.md).
