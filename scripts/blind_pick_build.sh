#!/usr/bin/env bash
# One side of a blind pick (M345): build the app at <sha> as the e2e job does
# (debug), and copy the server, the seed tool and the site into <out dir>.
# For .github/workflows/blind-pick.yml; never run it on the brain host.
#
#   scripts/blind_pick_build.sh <sha> <new out dir>
#
# The commit is built in its own git worktree. Its target/ is a link to this
# checkout's, so the second side reuses every dependency of the first; what a
# build leaves there is copied out before the next one replaces it.
set -euo pipefail

SHA="${1:?usage: blind_pick_build.sh <sha> <new out dir>}"
OUT="${2:?usage: blind_pick_build.sh <sha> <new out dir>}"
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "refusing: builds run in CI only" >&2; exit 2; }
[ ! -e "$OUT" ] || { echo "refusing: $OUT exists" >&2; exit 2; }

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TREE="$(mktemp -d)/tree"
cleanup() { git -C "$REPO" worktree remove --force "$TREE" 2>/dev/null || true; }
trap cleanup EXIT

git -C "$REPO" worktree add --quiet --detach "$TREE" "$SHA"
mkdir -p "$REPO/target" "$OUT"
ln -s "$REPO/target" "$TREE/target"

cd "$TREE"
# The names the main CI's e2e job builds and serves with. cargo-leptos empties
# the site folder itself before it writes.
export LEPTOS_OUTPUT_NAME=lol_team_companion LEPTOS_SITE_ROOT=target/site LEPTOS_SITE_PKG_DIR=pkg
cargo leptos build
cp target/debug/lol_team_companion "$OUT/"
cp -R target/site "$OUT/site"
cargo build --features ssr --bin seed
# Last, so a folder with a seed tool is a whole side.
cp target/debug/seed "$OUT/seed"
df -h / | tail -n 1
