#!/usr/bin/env bash
# Adds the dist config of a later commit to the checkout of an old tag.
# Then dist can build the tag. The workflow release-tag.yml runs it.
#
# Usage: dist-overlay.sh <config-ref>
# Run it at the root of the checkout. <config-ref> is the commit with the
# dist config, normally the commit of the workflow run.
set -euo pipefail

config_ref=${1:?usage: dist-overlay.sh <config-ref>}

if [[ -e dist-workspace.toml ]]; then
  echo "The checkout holds its own dist config, so the overlay changes nothing."
  exit 0
fi

git show "$config_ref:dist-workspace.toml" >dist-workspace.toml
mkdir -p .github/workflows
git show "$config_ref:.github/workflows/release.yml" >.github/workflows/release.yml

config_cargo=$(git show "$config_ref:Cargo.toml")
for table in package.metadata.dist profile.dist; do
  if grep -Fxq "[$table]" Cargo.toml; then
    echo "Cargo.toml of the checkout already has [$table]." >&2
    exit 1
  fi
  lines=$(awk -v header="[$table]" '
    $0 == header { keep = 1; print; next }
    /^\[/ { keep = 0 }
    keep && NF && !/^#/ { print }
  ' <<<"$config_cargo")
  if [[ -z $lines ]]; then
    echo "Cargo.toml of $config_ref has no [$table]." >&2
    exit 1
  fi
  printf '\n%s\n' "$lines" >>Cargo.toml
done

echo "The build source differs from the tag in these files only:"
git status --short
git --no-pager diff -- Cargo.toml
