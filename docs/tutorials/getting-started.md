# Getting started

Ever wanted to write your app's UI once and run it everywhere? That's the
idea behind GPUI Forge — a declarative layer over [GPUI](https://www.gpui.rs/).
You write (or draw) one `.forge.yaml` document. Every tool in the ecosystem
can read it — the playground, Forge Studio, and the preview hosts. The
compiler turns it into a native Rust app.

## The tools

| Tool | What it does |
|---|---|
| Web app | Browser playground + example showcase at [gpui-forge.rudeboy.dev](https://gpui-forge.rudeboy.dev) — no install |
| Forge Studio | Native workbench: palette, outline, inspector, live preview, themes |
| `forge` CLI | Scaffold, validate, format, build and package apps from documents |
| `forge-preview-<base>` | Out-of-process preview hosts Studio drives over IPC |

One document format, one set of catalogs. A doc that validates in one place
renders the same everywhere its base runs — that's the whole point.

## Requirements

- **Rust** via [rustup](https://rustup.rs) — the workspace builds on stable.
- **Node.js 20+** — only for hacking on the site/playground.
- **GStreamer** — only if you build `forge-lib-video` (see the
  [format reference](../reference/forge-yaml.md#base-and-library-prerequisites)).

## Try it in the browser

Don't want to install anything yet? Fair. Open
[the playground](https://gpui-forge.rudeboy.dev/playground): click components in
from the palette, edit props in the inspector, and watch the real gpui-kit
renderer paint them. The [examples page](https://gpui-forge.rudeboy.dev/examples)
renders every shipped demo — including ratatui docs drawn as terminal frames.

![The gpui-kit widget gallery, rendered by the Forge web canvas](../assets/tutorials/getting-started.png)

## Install Forge Studio

Each [release](https://github.com/skamansam/gpui-forge/releases) ships a
native installer per platform. Every installer registers the `.forge.yaml`
document type and puts Forge Studio in the app menu.

- **Windows** — `forge-studio-setup-windows-x86_64.exe`. Installs under
  `%LOCALAPPDATA%`, bundles the GStreamer runtime and adds the suite to
  your PATH.
- **macOS** — `gpui-forge-macos-*.dmg`. Drag `Forge Studio.app` into
  Applications. The bundle carries every binary Studio spawns plus the
  GStreamer dylibs and plugins it loads.
- **Linux** — `gpui-forge_*.deb` or `gpui-forge-*.rpm`. Registers the
  desktop entry, the `.forge.yaml` MIME type and the hicolor icons.
  The packages depend on the distro's GStreamer packages, so the
  package manager pulls them for you.

The Linux packages also wire the package manager to our repo on Pages.
Run `sudo apt update` once after a `.deb` install and every later upgrade
lands through `apt upgrade`. The `.rpm` registers the dnf repo for you —
`dnf upgrade` handles it from there. The GPG key lives at
`site/static/repo/gpui-forge.asc` and travels inside the `.deb`.

Prefer a portable dir? Raw `.tar.gz` and `.zip` archives ship too.

## Try it locally

```sh
git clone https://github.com/skamansam/gpui-forge
cd gpui-forge

cargo xtask studio                    # Forge Studio (needs a display)

cargo run -p forge-cli -- check examples/showcases/gpui-kit-showcase.forge.yaml
```

`cargo run -p forge-cli --` runs the `forge` binary from source. It's a
mouthful, so add an alias or `cargo install --path crates/forge-cli` if you
want `forge` on your PATH.

## Your first project

```sh
forge new hello          # forge.toml + app.forge.yaml
cd hello
forge check app.forge.yaml
forge build              # compiles a native app binary (dev profile)
./hello
```

Or in Studio: **File → New Project…** opens a four-step wizard — pick the
base, name the project, choose a folder, and it runs `forge new` for you.

## Where next

- [Build a markdown app](markdown-app.md) — first tutorial in the
  app-building series
- [The .forge.yaml format](../reference/forge-yaml.md) — the syntax every tool reads
- [Forge Studio](../explanation/studio.md) — the native workbench
- [Playground](../how-to/playground.md) — the browser app
- [forge CLI](../reference/forge-cli.md) — every command
