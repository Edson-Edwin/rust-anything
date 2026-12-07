#!/bin/sh
set -eu

list=${1:-.github/upstreams.json}
write=${UPSTREAM_WRITE:-0}

entries=$(jq -c '.[]' "$list")
printf '%s\n' "$entries" | while IFS= read -r entry; do
  [ -n "$entry" ] || continue
  repo=$(printf '%s' "$entry" | jq -r .repo)
  seen=$(printf '%s' "$entry" | jq -r .commit)
  ported=$(printf '%s' "$entry" | jq -r .ported)
  head=$(gh api "repos/$repo/commits/HEAD" --jq .sha)
  if [ "$head" = "$seen" ]; then
    echo "$repo: no commits after $seen"
    continue
  fi
  body=$(mktemp)
  {
    echo "[$repo](https://github.com/$repo) has commits after \`$seen\`, the commit rust-anything read for $ported:"
    echo
    gh api "repos/$repo/compare/$seen...$head" \
      --jq '.commits[] | "- [`\(.sha[0:8])`](\(.html_url)) \(.commit.message | split("\n")[0] | gsub("@"; "@​") | gsub("#"; "#​"))"'
    echo
    echo "Every change: https://github.com/$repo/compare/$seen...$head"
    echo
    echo "Read them and bring over what applies, then set \`commit\` for $repo in \`.github/upstreams.json\` to \`$head\` and close this issue."
  } >"$body"
  cat "$body"
  if [ "$write" = 1 ]; then
    title="Upstream changed: $repo"
    open=$(gh issue list --repo "$GITHUB_REPOSITORY" --state open --search "\"$title\" in:title" \
      --json number,title --jq "map(select(.title == \"$title\")) | .[0].number // empty")
    if [ -n "$open" ]; then
      gh issue edit "$open" --repo "$GITHUB_REPOSITORY" --body-file "$body"
    else
      gh issue create --repo "$GITHUB_REPOSITORY" --title "$title" --body-file "$body"
    fi
  fi
  rm -f "$body"
done
