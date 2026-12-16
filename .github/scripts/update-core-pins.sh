#!/bin/sh
set -eu

# Resolve the core revisions used by the updater. A core with a stable GitHub
# release follows its latest stable release; a core whose repository publishes
# none follows its default branch. Arqulators is a submodule of arqGBA, so its
# revision has to move with arqGBA rather than independently.

usage() {
	echo "usage: $0 [--write]" >&2
	exit 2
}

write=false
case "${1:-}" in
--write) write=true ;;
"") ;;
*) usage ;;
esac

taskfile="${TASKFILE:-taskfile.yml}"

repo_pin() {
	repo="$1"
	err=$(mktemp)
	if tag=$(gh api "repos/$repo/releases/latest" --jq .tag_name 2>"$err"); then
		sha=$(gh api "repos/$repo/commits/$tag" --jq .sha)
		rm -f "$err"
		printf '%s\n' "$sha"
		echo "  $repo: stable release $tag -> $sha" >&2
		return
	fi
	if ! grep -q 'HTTP 404' "$err"; then
		cat "$err" >&2
		rm -f "$err"
		echo "$repo: could not read its releases; not falling back to a branch" >&2
		exit 1
	fi
	rm -f "$err"
	sha=$(gh api "repos/$repo/commits/HEAD" --jq .sha)
	printf '%s\n' "$sha"
	echo "  $repo: no stable release, default branch -> $sha" >&2
}

valid_sha() {
	case "$1" in
	"" | *[!0-9a-f]*) return 1 ;;
	esac
	[ "${#1}" -eq 40 ]
}

mgba=$(repo_pin libretro/mgba)
gpsp=$(repo_pin libretro/gpsp)
gambatte=$(repo_pin libretro/gambatte-libretro)
dsperate=$(repo_pin beebono/DSperate)
arqgba=$(repo_pin Arqulation/arqGBA)

# Upstream can pin a post-release arqGBA commit while its latest stable release
# is older. Do not make the updater walk back over that pin.
current_arqgba=$(sed -n 's/^  ARQGBA_COMMIT: //p' "$taskfile")
if valid_sha "$current_arqgba" && [ "$current_arqgba" != "$arqgba" ]; then
	state=$(gh api "repos/Arqulation/arqGBA/compare/$arqgba...$current_arqgba" --jq .status)
	case "$state" in
	ahead | identical)
		echo "  Arqulation/arqGBA: keeping the newer pinned commit $current_arqgba" >&2
		arqgba="$current_arqgba"
		;;
	behind) ;;
	*)
		echo "Arqulation/arqGBA: the stable release and the current pin diverged" >&2
		exit 1
		;;
	esac
fi

arqulators=$(gh api "repos/Arqulation/arqGBA/contents/arqulators?ref=$arqgba" --jq .sha)
echo "  Arqulation/Arqulators: arqGBA submodule -> $arqulators" >&2

for sha in "$mgba" "$gpsp" "$gambatte" "$dsperate" "$arqgba" "$arqulators"; do
	valid_sha "$sha" || {
		echo "not a commit SHA: $sha" >&2
		exit 1
	}
done

if [ "$write" = false ]; then
	printf 'MGBA_COMMIT=%s\n' "$mgba"
	printf 'GPSP_COMMIT=%s\n' "$gpsp"
	printf 'GAMBATTE_COMMIT=%s\n' "$gambatte"
	printf 'DSPERATE_COMMIT=%s\n' "$dsperate"
	printf 'ARQGBA_COMMIT=%s\n' "$arqgba"
	printf 'ARQULATORS_COMMIT=%s\n' "$arqulators"
	exit 0
fi

set_pin() {
	name="$1" value="$2"
	count=$(grep -c "^  $name: " "$taskfile" || true)
	[ "$count" -eq 1 ] || {
		echo "$taskfile: expected one $name pin, found $count" >&2
		exit 1
	}
	NAME="$name" VALUE="$value" perl -pi -e 's/^  \Q$ENV{NAME}\E: .*/  $ENV{NAME}: $ENV{VALUE}/' "$taskfile"
}

set_pin MGBA_COMMIT "$mgba"
set_pin GPSP_COMMIT "$gpsp"
set_pin GAMBATTE_COMMIT "$gambatte"
set_pin DSPERATE_COMMIT "$dsperate"
set_pin ARQGBA_COMMIT "$arqgba"
set_pin ARQULATORS_COMMIT "$arqulators"
