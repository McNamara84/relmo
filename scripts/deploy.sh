#!/usr/bin/env bash
# Puts docker-compose.<target>.yml with the given image on the branch "deploy/<target>", from
# where Portainer deploys it. The branch contains nothing else and keeps its history, so that
# every earlier state can be restored.
set -euo pipefail

target="${1:-}"
image="${2:-}"
if [[ ! "$target" =~ ^(stage|prod)$ || ! "$image" =~ ^ghcr\.io/mcnamara84/relmo@sha256:[0-9a-f]{64}$ ]]; then
  echo "Usage: deploy.sh stage|prod ghcr.io/mcnamara84/relmo@sha256:<digest>" >&2
  exit 2
fi

file="docker-compose.$target.yml"
branch="refs/heads/deploy/$target"
template=ghcr.io/mcnamara84/relmo:deployment-template
source="$(git rev-parse HEAD)"

if [[ "$(grep --count --fixed-strings "$template" "$file")" == 0 ]]; then
  echo "$file does not contain $template" >&2
  exit 1
fi

# A newer commit brings its own deployment to Stage. Prod gets releases, whatever main does.
if [[ "$target" == stage && "$(git ls-remote origin refs/heads/main | cut -f 1)" != "$source" ]]; then
  echo "main has moved on, Stage stays as it is."
  exit 0
fi

blob="$(sed "s|$template|$image|g" "$file" | git hash-object -w --stdin)"
tree="$(printf '100644 blob %s\t%s\n' "$blob" "$file" | git mktree)"

parent=()
if git fetch --quiet --depth=1 origin "$branch" 2>/dev/null; then
  if [[ "$(git rev-parse 'FETCH_HEAD^{tree}')" == "$tree" ]]; then
    echo "deploy/$target already uses this image."
    exit 0
  fi
  parent=(-p "$(git rev-parse FETCH_HEAD)")
fi

commit="$(git commit-tree "$tree" "${parent[@]}" -m "Deploy $source to ${target^}")"
git push origin "$commit:$branch"
