#!/bin/sh
# Refresh the pinned core revisions in taskfile.yml from upstream.
#
# The release workflow runs this before the device build so every new card
# carries the newest upstream core. The build that follows is the safety net:
# if an upstream change breaks a patch, the workflow fails and no release is
# published, instead of silently shipping a broken core.
#
# Environment:
#   GH_TOKEN   - token for the GitHub API; avoids anonymous rate limits.
#   SLOT_CORES - space-separated subset of: armgba mgba gpsp gambatte dsperate.
#                Defaults to all five. Set to "" to keep every pinned revision.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
taskfile="$root/taskfile.yml"
api_base=${GITHUB_API_URL:-https://api.github.com}

for tool in curl jq; do
	command -v "$tool" >/dev/null 2>&1 || { echo "$tool is required" >&2; exit 1; }
done

api() {
	if [ -n "${GH_TOKEN:-}" ]; then
		curl -fsSL --retry 3 --retry-all-errors -H "Authorization: Bearer $GH_TOKEN" "$1"
	else
		curl -fsSL --retry 3 --retry-all-errors "$1"
	fi
}

# Resolve a tag to the commit it points at, following annotated tags.
tag_commit() {
	repo=$1 tag=$2
	sha=$(api "$api_base/repos/$repo/git/ref/tags/$tag" | jq -r '.object.sha // empty')
	[ -n "$sha" ] || return 1
	type=$(api "$api_base/repos/$repo/git/objects/$sha" | jq -r '.type // empty')
	if [ "$type" = "tag" ]; then
		sha=$(api "$api_base/repos/$repo/git/tags/$sha" | jq -r '.object.sha // empty')
	fi
	[ -n "$sha" ] || return 1
	printf '%s\n' "$sha"
}

# Repositories that publish releases (armGBA, DSperate) track the newest tag.
latest_release_commit() {
	repo=$1
	tag=$(api "$api_base/repos/$repo/releases/latest" | jq -r '.tag_name // empty')
	[ -n "$tag" ] || return 1
	tag_commit "$repo" "$tag"
}

# libretro repositories do not publish releases; track the default branch.
default_branch_commit() {
	repo=$1
	branch=$(api "$api_base/repos/$repo" | jq -r '.default_branch // empty')
	[ -n "$branch" ] || branch=master
	sha=$(api "$api_base/repos/$repo/commits/$branch" | jq -r '.sha // empty')
	[ -n "$sha" ] || return 1
	printf '%s\n' "$sha"
}

refresh() {
	name=$1 var=$2 repo=$3 kind=$4
	case " ${SLOT_CORES-armgba mgba gpsp gambatte dsperate} " in
		*" $name "*) ;;
		*) return 0 ;;
	esac

	if [ "$kind" = release ]; then
		new=$(latest_release_commit "$repo" 2>/dev/null) || new=
	else
		new=$(default_branch_commit "$repo" 2>/dev/null) || new=
	fi

	old=$(sed -n "s/^  $var: *//p" "$taskfile" | head -n 1)
	if [ -z "$new" ]; then
		echo "::warning::Cannot resolve the latest $name revision from $repo; keeping $old" >&2
		return 0
	fi
	if [ "$old" = "$new" ]; then
		rows="$rows
| $name | \`$var\` | \`$old\` | up to date |"
		return 0
	fi

	tmp="$taskfile.tmp.$$"
	sed "s/^  $var: .*/  $var: $new/" "$taskfile" > "$tmp"
	mv "$tmp" "$taskfile"
	rows="$rows
| $name | \`$var\` | \`$old\` | \`$new\` |"
	updated=1
}

rows="| Core | Variable | Pinned | Resolved |
| --- | --- | --- | --- |"
updated=0

refresh armgba   ARMGBA_COMMIT   MagnominusGit/armGBA      release
refresh dsperate DSPERATE_COMMIT beebono/DSperate          release
refresh mgba     MGBA_COMMIT     libretro/mgba             branch
refresh gpsp     GPSP_COMMIT     libretro/gpsp             branch
refresh gambatte GAMBATTE_COMMIT libretro/gambatte-libretro branch

{
	echo "## Core versions for this build"
	echo
	printf '%s\n' "$rows"
	echo
	if [ "$updated" = 1 ]; then
		echo "taskfile.yml was refreshed from upstream before this build."
	else
		echo "Every pinned core revision was already current."
	fi
} >> "${GITHUB_STEP_SUMMARY:-/dev/null}"

printf 'Core refresh:\n%s\n' "$rows"
