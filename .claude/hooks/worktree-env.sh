#!/usr/bin/env sh
# Session start: make sure this checkout has its `.env.worktree` (from the
# committed example) and, if its builds have no name yet, tell the agent to
# give them one. What it prints goes into the session's context.
root=$(git rev-parse --show-toplevel 2>/dev/null || pwd)
file="$root/.env.worktree"
[ -f "$file" ] || cp "$root/.env.worktree.example" "$file" 2>/dev/null
if ! grep -Eq '^[[:space:]]*KOI_BUILD_NAME[[:space:]]*=[[:space:]]*"?[^"[:space:]]' "$file" 2>/dev/null; then
  echo "This checkout's Koi builds have no name. Before the first build, set KOI_BUILD_NAME in $file to a few words saying what this session works on. The name shows in the build's corner and names its copy of the installed Koi's settings."
fi
exit 0
