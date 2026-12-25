#!/usr/bin/env bash
# The steps of the workflow `publish` (.github/workflows/publish.yml) that talk to GitHub. Not for use by hand,
# but for `notes`. Before the approval everything here only reads.
#
#   publish.sh plan                     checks everything that must hold; gives the commit of the Release
#   publish.sh fetch <name> <folder>    unpacks an artifact of this run
#   publish.sh ready <folder>           gives the fingerprint of the files; writes the summary for the owner
#   publish.sh publish <folder> <root>  checks again, makes a draft with the files, then the Release and its tag
#   publish.sh merge                    merges the release pull request into main with a merge commit
#   publish.sh notes <root>             prints the release notes made from <root>/CHANGELOG.md
#
# Environment: GH_TOKEN, GITHUB_REPOSITORY, VERSION (4.1.0), PULL (number of the pull request). After `plan`
# also COMMIT, for `publish` also FILES (the fingerprint that `ready` gave).
set -euo pipefail

api() { gh api "$@"; }
stop() {
  echo "::error::$1" >&2
  exit 1
}
output() { echo "$1=$2" >>"${GITHUB_OUTPUT:-/dev/stdout}"; }
repo="repos/${GITHUB_REPOSITORY:-}"
tag="v${VERSION:-}"

# head_is <commit>: the pull request is still open, for main, and ends in this commit
head_is() {
  local now
  now=$(api "$repo/pulls/$PULL" --jq '[.state, .base.ref, .head.sha] | join(" ")')
  if [ "$now" != "open main $1" ]; then stop "pull request #$PULL is now '$now', expected 'open main $1'"; fi
}

# at_commit <commit> <path>: the text of a file at a commit
at_commit() { api -H 'Accept: application/vnd.github.raw+json' "$repo/contents/$2?ref=$1"; }

# workflows <commit>: name and blob of every workflow file at a commit
workflows() { api "$repo/contents/.github/workflows?ref=$1" --jq '.[] | "\(.name) \(.sha)"' | LC_ALL=C sort; }

# workflows_on_main <commit>: the token of a workflow may not tag or merge a commit that brings workflow files
# main does not have. GitHub then answers 404, which says nothing.
workflows_on_main() {
  local there ours new
  there=$(workflows "$1")
  ours=$(workflows main)
  new=$(LC_ALL=C comm -23 <(echo "$there") <(echo "$ours") | cut -d ' ' -f 1 | tr '\n' ' ')
  [ -z "$new" ] || stop "bring these workflow files to main first, with a pull request of their own: $new"
}

# tag_commit: the commit of the tag, nothing when the tag is free. Any error but "not found" stops: a tag that
# cannot be looked up is not a tag that is free.
tag_commit() {
  local answer
  if answer=$(api "$repo/git/ref/tags/$tag" --jq .object.sha 2>&1); then
    printf '%s' "$answer"
  else
    case "$answer" in *"HTTP 404"*) ;; *) stop "cannot look up the tag $tag: $answer" ;; esac
  fi
}

# files_in <folder>, files_on <release id>: SHA-256 and name of every file, in one order
files_in() { (cd "$1" && sha256sum -- * | LC_ALL=C sort -k 2); }
files_on() {
  api "$repo/releases/$1/assets?per_page=100" --jq '.[] | "\(.digest // "none")  \(.name)"' | sed 's/^sha256://' | LC_ALL=C sort -k 2
}
fingerprint() { sha256sum | cut -d ' ' -f 1; }

plan() {
  [[ $VERSION =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || stop "the version must look like 4.1.0"
  [[ $PULL =~ ^[0-9]+$ ]] || stop "the pull request must be a number"

  # Without this rule the job `publish` would not wait for anybody.
  local reviewers
  reviewers=$(api "$repo/environments/release" --jq '[.protection_rules[]? | select(.type == "required_reviewers") | .reviewers[]] | length' || true)
  [[ $reviewers =~ ^[1-9][0-9]*$ ]] ||
    stop "the environment 'release' has no required reviewer (Settings, Environments; docs/maintainers/RELEASING.md)"

  local state base from draft head
  read -r state base from draft head < <(api "$repo/pulls/$PULL" --jq '[.state, .base.ref, (.head.repo.full_name // "none"), .draft, .head.sha] | join(" ")')
  [ "$state $base $from $draft" = "open main $GITHUB_REPOSITORY false" ] ||
    stop "pull request #$PULL must be open, ready, for main and from this repository; it is: $state $base $from draft=$draft"
  # GitHub works out `mergeable` in the background: null means not yet.
  local able=null
  for _ in 1 2 3 4 5 6; do
    able=$(api "$repo/pulls/$PULL" --jq '.mergeable')
    if [ "$able" != null ]; then break; fi
    sleep 5
  done
  [ "$able" = true ] || stop "pull request #$PULL cannot be merged into main without conflicts"

  local bundle source
  bundle=$(at_commit "$head" .claude-plugin/marketplace.json | jq -r .metadata.version)
  [ "$bundle" = "$VERSION" ] || stop "marketplace.json at $head says $bundle, not $VERSION"
  source=$(at_commit "$head" plugins/q-core/boot/SOURCE | tr -d '\r\n')
  [ "$source" = "https://github.com/$GITHUB_REPOSITORY/releases/download/$tag" ] || stop "boot/SOURCE at $head is not the address of $tag"

  local workflow result
  for workflow in rust release; do
    result=$(api -X GET "$repo/actions/workflows/$workflow.yml/runs" -f head_sha="$head" -f per_page=1 --jq '.workflow_runs[0] | "\(.status) \(.conclusion)"')
    [ "$result" = "completed success" ] || stop "the last run of the workflow '$workflow' on $head is not green: $result"
  done

  workflows_on_main "$head"

  local at
  at=$(tag_commit)
  if [ "$at" = "$head" ]; then stop "$tag is there already. If its Release is good and only the merge is missing: RELEASING.md, 'When the run is red'"; fi
  [ -z "$at" ] || stop "the tag $tag exists already, on $at"
  output commit "$head"
  echo "$tag will be $head"
}

# notes <root>: a head with the install lines and the hashes, then the section of this version from the
# CHANGELOG, with relative links turned into links to the tag
notes() {
  local base section previous windows linux
  base="https://github.com/$GITHUB_REPOSITORY/blob/$tag/"
  section=$(awk -v head="## [$VERSION] " 'index($0, head) == 1 { on = 1; next } /^## \[/ { on = 0 } on' "$1/CHANGELOG.md")
  [ -n "$section" ] || stop "CHANGELOG.md has no section for $VERSION"
  previous=$(sed -n 's/^## \[\([^]]*\)\].*/\1/p' "$1/CHANGELOG.md" | sed -n 2p)
  windows=$(hash_of "$1" q.exe)
  linux=$(hash_of "$1" linux-x64/q)
  cat <<END
# Q Kit $VERSION

**Install:** \`/plugin marketplace add $GITHUB_REPOSITORY\`, then \`/plugin install q-<plugin>@qkit\`; \`q-core\` comes with it. The first session downloads one program, \`q\` (about 16 MB), and checks its SHA-256.

**Upgrade** from $previous: \`claude plugin marketplace update qkit\`, then \`claude plugin update q-<plugin>@qkit\` for each plugin you use. From an older version or a folder install: [UPGRADING.en.md](${base}UPGRADING.en.md), or let Claude do it: [UPGRADE-WITH-CLAUDE.en.md](${base}UPGRADE-WITH-CLAUDE.en.md).

**macOS and Linux arm64: stay on 3.1.0.** There is no newer program for them. Fix the marketplace to \`v3.1.0\` before you update: [Stay on 3.1.0](${base}UPGRADING.en.md#stay-on-310).

| File | What it is | SHA-256 |
|---|---|---|
| \`q-windows-x64.exe\` | The program for Windows x64; Q Kit downloads it by itself | \`$windows\` |
| \`q-linux-x64\` | The program for Linux x64, static | \`$linux\` |

\`qkit-$tag.zip\` is the whole set, \`q-<plugin>-$tag.zip\` one plugin, \`THIRD-PARTY-LICENSES.txt\` the licences of what the programs contain, \`SHA256SUMS.txt\` the hashes of the zips. Everything here was built from the tagged commit by the workflow \`publish\`.
$(printf '%s\n' "$section" | sed -E 's/\]\((https?:|#)/]\x01\1/g; s/\]\(/]('"${base//\//\\/}"'/g; s/\]\x01/](/g')
END
}

# hash_of <root> <name>: the SHA-256 that boot/SHA256SUMS gives for a program
hash_of() {
  local sum
  sum=$(awk -v name="$2" '$2 == name { print $1 }' "$1/plugins/q-core/boot/SHA256SUMS")
  [[ $sum =~ ^[0-9a-f]{64}$ ]] || stop "boot/SHA256SUMS has no hash for $2"
  printf '%s' "$sum"
}

fetch() {
  local id zip="$RUNNER_TEMP/$1.zip"
  id=$(api -X GET "$repo/actions/runs/$GITHUB_RUN_ID/artifacts" -f name="$1" --jq '.artifacts | max_by(.created_at) | .id')
  api "$repo/actions/artifacts/$id/zip" >"$zip"
  mkdir -p "$2"
  unzip -q -o "$zip" -d "$2"
}

ready() {
  local list
  list=$(files_in "$1")
  output files "$(fingerprint <<<"$list")"
  {
    echo "## Q Kit $VERSION is ready"
    echo
    echo "Commit \`$COMMIT\`, pull request #$PULL. Nothing is public yet."
    echo
    echo "**Approve** makes the tag \`$tag\`, publishes the Release, installs it on Linux and Windows and, when that works, merges #$PULL into \`main\`. A published Release cannot be taken back or changed. **Reject** leaves nothing behind."
    echo
    echo '```text'
    echo "$list"
    echo '```'
  } >>"${GITHUB_STEP_SUMMARY:-/dev/stdout}"
}

publish() {
  local folder=$1 root=$2 list at
  list=$(files_in "$folder")
  [ "$(fingerprint <<<"$list")" = "$FILES" ] || stop "these are not the files that were approved"
  grep -qx "$(hash_of "$root" q.exe)  q-windows-x64.exe" <<<"$list" || stop "q-windows-x64.exe is not the one in boot/SHA256SUMS"
  grep -qx "$(hash_of "$root" linux-x64/q)  q-linux-x64" <<<"$list" || stop "q-linux-x64 is not the one in boot/SHA256SUMS"
  notes "$root" >"$RUNNER_TEMP/notes.md"

  at=$(tag_commit)
  if [ "$at" = "$COMMIT" ]; then
    # A second run of this job after a Release that went through.
    local public
    public=$(api "$repo/releases/tags/$tag" --jq .id)
    [ "$(files_on "$public")" = "$list" ] || stop "the Release $tag is public with other files: do not merge"
    echo "$tag is published already"
    return
  fi
  [ -z "$at" ] || stop "the tag $tag is on $at, not on $COMMIT"
  head_is "$COMMIT"
  workflows_on_main "$COMMIT"

  # Drafts that an earlier run of this workflow left. A draft or Release of anyone else is not touched.
  local old
  for old in $(api "$repo/releases?per_page=100" --jq ".[] | select(.draft and .tag_name == \"$tag\" and .author.login == \"github-actions[bot]\") | .id"); do
    echo "removing the draft $old of an earlier run"
    api -X DELETE "$repo/releases/$old"
  done
  old=$(api "$repo/releases?per_page=100" --jq "[.[] | select(.tag_name == \"$tag\")] | length")
  [ "$old" = 0 ] || stop "there is a Release or a draft for $tag that this workflow did not make; look at it first"

  local id file there
  id=$(jq -n --arg tag "$tag" --arg commit "$COMMIT" --arg name "Q Kit $VERSION" --rawfile body "$RUNNER_TEMP/notes.md" \
    '{tag_name: $tag, target_commitish: $commit, name: $name, body: $body, draft: true}' |
    api -X POST "$repo/releases" --input - --jq .id)
  for file in "$folder"/*; do
    api -X POST "https://uploads.github.com/$repo/releases/$id/assets?name=$(basename "$file")" \
      -H 'Content-Type: application/octet-stream' --input "$file" --jq '"\(.name) \(.size)"'
  done
  # GitHub works out the digest of a new file in the background.
  for _ in 1 2 3 4 5 6; do
    there=$(files_on "$id")
    if ! grep -q '^none ' <<<"$there"; then break; fi
    sleep 5
  done
  if [ "$there" != "$list" ]; then
    diff <(echo "$list") <(echo "$there") || true
    stop "the draft does not hold exactly the approved files"
  fi

  # An existing tag would win over the commit of the draft.
  at=$(tag_commit)
  [ -z "$at" ] || stop "somebody made the tag $tag just now, on $at"
  api -X PATCH "$repo/releases/$id" -F draft=false -f make_latest=true --jq .html_url
  at=$(tag_commit)
  [ "$at" = "$COMMIT" ] || stop "the tag $tag is on '$at', not on $COMMIT: do not merge"
}

merge() {
  # A second run of this job after a merge that went through has nothing left to do.
  if [ "$(api "$repo/pulls/$PULL" --jq '"\(.merged) \(.head.sha)"')" = "true $COMMIT" ]; then
    echo "#$PULL is merged already"
    return
  fi
  head_is "$COMMIT"
  api -X PUT "$repo/pulls/$PULL/merge" -f merge_method=merge -f sha="$COMMIT" \
    -f commit_title="Merge pull request #$PULL: Q Kit $VERSION" -f commit_message="Published as $tag." --jq .message ||
    stop "$tag is public and works, but GitHub refused the merge: RELEASING.md, 'When the run is red'"
}

case "${1:-}" in
  plan | merge) "$1" ;;
  ready | notes) "$1" "${2:?a folder}" ;;
  fetch | publish) "$1" "${2:?}" "${3:?a folder}" ;;
  *) stop "unknown step '${1:-}'" ;;
esac
