#!/bin/sh
# Installs this repository's git hooks: the secret scan before every commit and before every push. Run it once in a
# clone; its work trees share the hooks. Run it again after scripts/hooks or scripts/secret-scan.sh change.
#
#   scripts/install-hooks.sh           install; refuses to replace a hook that is not one of ours
#   scripts/install-hooks.sh --force   replace whatever is there
#
# The hooks go to the clone's own hooks folder (.git/hooks, or core.hooksPath if that is set), with a copy of the
# scanner and its allow list beside them: a work tree on a branch cut before the scan existed is scanned with that
# copy.
set -eu
force=0
[ "${1:-}" = --force ] && force=1
here=$(cd "$(dirname "$0")" && pwd)
hooks=$(git rev-parse --git-path hooks)
mkdir -p "$hooks"
for hook in pre-commit pre-push; do
  if [ -e "$hooks/$hook" ] && [ $force -eq 0 ] && ! grep -q 'scripts/install-hooks.sh' "$hooks/$hook"; then
    echo "install-hooks: $hooks/$hook is a hook of your own; add a call to scripts/secret-scan.sh to it, or run with --force" >&2
    exit 1
  fi
done
for hook in pre-commit pre-push; do
  cp "$here/hooks/$hook" "$hooks/$hook"
  chmod 755 "$hooks/$hook"
done
cp "$here/secret-scan.sh" "$here/secret-scan.allow" "$hooks/"
echo "install-hooks: pre-commit and pre-push installed in $hooks"
