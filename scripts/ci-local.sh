#!/usr/bin/env bash
# Local CI parity for the platform this clone runs on. Wired as a prek
# pre-push hook (see .pre-commit-config.yaml).
#
# Fast mode (default) covers the failures that hit most pushes: fmt,
# clippy, ste, workspace tests, schemas, the spec guard and base-guards.
# Full mode — `ci-local.sh --full` or CI_LOCAL_FULL=1 — adds the
# foreign-base preview hosts, the wasm canvas legs and the npm lockfile
# check. Those legs cost minutes each and CI runs them on every PR, so
# the hook stays fast by default.
set -euo pipefail
cd "$(dirname "$0")/.."

FULL=0
for arg in "$@"; do [ "$arg" = "--full" ] && FULL=1; done
[ "${CI_LOCAL_FULL:-0}" = "1" ] && FULL=1

# fmt --check + clippy --workspace --all-targets -D warnings + ste +
# cargo test --workspace. The test leg covers published_schemas_are_fresh.
echo "==> xtask ci (fmt, clippy, ste, workspace tests)"
cargo xtask ci

# Direct freshness check — the same drift CI's spec job caught.
echo "==> published JSON schemas fresh"
cargo xtask schemas --check

echo "==> forge-spec stays GPUI-free"
if cargo tree -p forge-spec --locked -e normal \
    | grep -E '(^|[^a-z-])(gpui|gpui-pre|bezel-gpui|adabraka-gpui)( |$)'; then
  echo "error: forge-spec depends on GPUI" >&2
  exit 1
fi

# CI's setup-rust-toolchain action injects RUSTFLAGS="-D warnings". Pass it
# here too, or an unused import stays a silent warning locally and fails
# remotely.
echo "==> base feature guards"
for features in base-adabraka base-bezel,base-guise; do
  if RUSTFLAGS="-D warnings" cargo check -p gpui-forge-runtime --locked \
      --no-default-features --features "$features" >/dev/null 2>&1; then
    echo "error: '$features' unexpectedly compiled" >&2
    exit 1
  fi
done
if ! RUSTFLAGS="-D warnings" cargo check -p gpui-forge-runtime --locked \
    --no-default-features >/dev/null 2>&1; then
  echo "error: feature-free build broke" >&2
  exit 1
fi

if [ "$FULL" = 1 ]; then
  # Per-base preview hosts. The release build treats them as best-effort,
  # so without this a broken host only shows up as a release annotation.
  echo "==> per-base preview hosts"
  for base in guise bezel ratatui iced; do
    RUSTFLAGS="-D warnings" cargo check -p forge-preview --bin "forge-preview-$base" \
      --locked --no-default-features --features "base-$base"
  done

  # `cargo check` per wasm base — compile-level parity with the site
  # canvas legs without paying for a full wasm build. iced and ratatui
  # graphs are stable-clean. gpui-kit and bezel need nightly for
  # wasm_thread's stdarch_wasm_atomic_wait — matching build-canvas.sh's
  # toolchain map.
  echo "==> wasm canvas checks (all bases)"
  for pair in "stable:base-iced" "stable:base-ratatui" "+nightly:base-gpui-kit" "+nightly:base-bezel"; do
    tc="${pair%%:*}"
    feat="${pair##*:}"
    echo "    $feat (${tc:-stable})"
    if [ "$tc" = "+nightly" ]; then
      cargo +nightly check -p forge-web-canvas --locked --no-default-features \
        --features "$feat" --target wasm32-unknown-unknown
    else
      cargo check -p forge-web-canvas --locked --no-default-features \
        --features "$feat" --target wasm32-unknown-unknown
    fi
  done

  # The site job runs `npm ci` on Node 22, which ships npm 10. Check the
  # lockfile against npm 10 in dry-run mode. Newer npm can leave optional
  # wasm32 binding deps unresolved, and only `npm ci` catches that drift.
  # The site engines demand a modern node. A bare-PATH hook can land on
  # an old system node, so prefer the newest nvm install when one exists.
  if [ -f site/package-lock.json ]; then
    echo "==> site lockfile in sync (npm ci)"
    NODEBIN=$(ls -d "$HOME"/.nvm/versions/node/*/bin 2>/dev/null | sort -V | tail -1)
    [ -n "$NODEBIN" ] && export PATH="$NODEBIN:$PATH"
    (cd site && npx -y npm@10 ci --dry-run)
  fi
else
  echo "==> fast mode: skipping foreign hosts, wasm legs and npm check"
  echo "    (ci-local.sh --full or CI_LOCAL_FULL=1 runs them — CI always does)"
fi

echo "==> local CI parity: all green"
