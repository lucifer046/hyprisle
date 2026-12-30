#!/usr/bin/env bash
# Publishes a new version: packaging/release.sh 0.2.0
# GitHub then builds it, and every copy that runs finds it within a few hours.
set -euo pipefail
fail() { printf '\033[1;31mxx\033[0m %s\n' "$*" >&2; exit 1; }

cd "$(dirname "$(readlink -f "$0")")/.."
v=${1:-}
[[ $v =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "Say which version: packaging/release.sh 0.2.0"
git remote get-url origin >/dev/null 2>&1 || fail "There is no repository on GitHub to publish to yet."
[[ $(git branch --show-current) == main ]] || fail "Go to the branch main first."
[[ -z $(git status --porcelain) ]] || fail "Commit your changes first."
! git rev-parse -q --verify "refs/tags/v$v" >/dev/null || fail "There is a version $v already."
[[ $(awk -v v="$v" '/^## /{on = ($2 == v)} on && !/^## /' CHANGELOG.md) =~ [^[:space:]] ]] || fail "Write in CHANGELOG.md what is new, below a line '## $v'."

if ! grep -qx "version = \"$v\"" Cargo.toml; then
  sed -i "0,/^version = \".*\"/s//version = \"$v\"/" Cargo.toml
  cargo update --workspace --offline --quiet
  git commit --quiet -m "Version $v" Cargo.toml Cargo.lock
fi
git tag "v$v"
git push origin main "v$v"
echo "GitHub builds version $v now. It is out when the workflow 'release' has ended, in about ten minutes."
