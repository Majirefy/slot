#!/bin/sh
set -eu

here="$(cd "$(dirname "$0")" && pwd)"
tarball="${1:?usage: run.sh TARBALL [PATCHDIR]}"
patches="${2:-$here/..}"
cc="${CC:-cc}"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

top="$(tar -tzf "$tarball" | head -1 | cut -d/ -f1)"
tar -xzf "$tarball" -C "$work"
src="$work/$top"
[ -f "$src/serial_proto.c" ] || { echo "$tarball has no $top/serial_proto.c" >&2; exit 1; }

asan="-fsanitize=address"
if ! echo 'int main(void){return 0;}' | "$cc" $asan -x c -o "$work/probe" - 2>/dev/null; then
	echo "note: $cc has no working -fsanitize=address, running on assertions alone"
	asan=""
fi

build() {
	mkdir -p "$1"
	cp "$src/serial_proto.c" "$src/serial.h" "$1/"
	"$cc" -I"$1" -I"$here" $asan -g -O1 -o "$1/awtest" "$here/awtest.c"
}

build "$work/unpatched"
for p in "$patches"/*.patch; do
	git -C "$src" apply -p1 "$p"
done
build "$work/patched"

# Upstream replaced the peer queue whose underflow this test guarded. The unpatched
# core now passes, so the remaining requirement is that our session reset still
# compiles, runs, and does not reintroduce the overflow.
if "$work/unpatched/awtest" >"$work/unpatched.log" 2>&1; then
	echo "ok: unpatched gpSP already holds the queue-length invariant"
else
	echo "note: unpatched gpSP still fails the queue-length invariant"
fi

if ! "$work/patched/awtest"; then
	echo "FAIL: patched gpSP still overflows the peer queue" >&2
	exit 1
fi
for fn in netpacket_start netpacket_stop; do
	sed -n "/^static void $fn/,/^}/p" "$src/libretro/libretro.c" |
		grep -q 'serialproto_reset();' ||
		{ echo "FAIL: $fn does not reset serial state" >&2; exit 1; }
done
echo "ok: patched gpSP holds the queue-length invariant and resets both session ends"
