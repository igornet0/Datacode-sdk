#!/usr/bin/env bash
# Remove the leftover ABI submodule worktree at the pre-2c8e0df path.
#
# The datacode_abi submodule moved from datacode_abi/ to crates/datacode_abi/.
# Git keeps the old worktree on disk when an existing clone updates, so it shows
# up as untracked and can be added by accident. This script removes only that
# stale directory and never the shared gitdir (.git/modules/datacode_abi), which
# the active submodule still uses.
#
# Usage:
#   tools/remove-legacy-abi-worktree.sh          # show what would be removed
#   tools/remove-legacy-abi-worktree.sh --force  # actually remove it

set -euo pipefail

ROOT="$(git rev-parse --show-toplevel 2>/dev/null)" || {
  echo "error: not inside a git repository" >&2
  exit 1
}

OLD="$ROOT/datacode_abi"
NEW="$ROOT/crates/datacode_abi"

if [[ ! -d "$OLD" ]]; then
  echo "Nothing to do: $OLD does not exist."
  exit 0
fi

if [[ ! -e "$NEW/.git" ]]; then
  echo "error: $NEW is not an initialized submodule;" >&2
  echo "run 'git submodule update --init --recursive' first." >&2
  exit 1
fi

if git -C "$ROOT" ls-files --error-unmatch -- datacode_abi >/dev/null 2>&1; then
  echo "error: datacode_abi is tracked at the current commit;" >&2
  echo "this clone still uses the old layout." >&2
  exit 1
fi

if [[ "${1:-}" != "--force" ]]; then
  echo "Will remove stale worktree: $OLD"
  echo "Shared gitdir is kept:       $ROOT/.git/modules/datacode_abi"
  echo "Re-run with --force to delete it."
  exit 1
fi

rm -rf "$OLD"
echo "Removed $OLD"
