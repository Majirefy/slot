#!/bin/sh
set -eu

here="$(cd "$(dirname "$0")" && pwd)"

device_cflags="-mcpu=cortex-a53"
cmake_version="3.28.6"

usage() {
	echo "usage: $0 stamp COMMIT ARQULATORS_COMMIT | build COMMIT ARQULATORS_COMMIT TARBALL ARQULATORS_TARBALL WORKDIR OUT" >&2
	exit 2
}

sha256() {
	if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi |
		cut -d' ' -f1
}

stamp() {
	echo "commit=$1"
	echo "arqulators=$2"
	echo "source=https://github.com/Arqulation/arqGBA/archive/$1.tar.gz"
	echo "submodule_source=https://github.com/Arqulation/Arqulators/archive/$2.tar.gz"
	echo "recipe=cmake -DCMAKE_BUILD_TYPE=Release, target arq_gba_libretro"
	echo "device_cflags=$device_cflags"
	for p in "$here"/*.patch; do
		echo "patch=$(basename "$p") sha256:$(sha256 "$p")"
	done
}

build() {
	commit="$1" arqulators="$2" tarball="$3" arqulators_tarball="$4" work="$5" out="$6"
	src="$work/arqGBA-$commit"

	rm -rf "$work"
	mkdir -p "$work"
	# The build image has no cmake, and the bullseye package no longer installs.
	command -v cmake >/dev/null 2>&1 || {
		curl -fsSL "https://github.com/Kitware/CMake/releases/download/v$cmake_version/cmake-$cmake_version-linux-$(uname -m).tar.gz" |
			tar -xz -C "$work"
		PATH="$work/cmake-$cmake_version-linux-$(uname -m)/bin:$PATH"
	}
	tar -xzf "$tarball" -C "$work"
	if [ ! -f "$src/CMakeLists.txt" ]; then
		echo "$tarball does not hold arqGBA-$commit/CMakeLists.txt" >&2
		exit 1
	fi
	mkdir -p "$src/arqulators"
	tar -xzf "$arqulators_tarball" --strip-components=1 -C "$src/arqulators"
	if [ ! -f "$src/arqulators/CMakeLists.txt" ]; then
		echo "Arqulators-$arqulators does not hold CMakeLists.txt" >&2
		exit 1
	fi

	for p in "$here"/*.patch; do
		patch -p1 --batch --forward -d "$src" <"$p"
	done

	cmake -S "$src" -B "$work/build" -DCMAKE_BUILD_TYPE=Release \
		-DCMAKE_C_FLAGS="$device_cflags" -DCMAKE_CXX_FLAGS="$device_cflags"
	cmake --build "$work/build" --target arq_gba_libretro -j"$(getconf _NPROCESSORS_ONLN)"

	mkdir -p "$(dirname "$out")"
	cp "$work/build/arq_gba_libretro.so" "$out"
	stamp "$commit" "$arqulators" >"$out.meta"
}

case "${1:-}" in
stamp)
	[ $# -eq 3 ] && [ -n "$2" ] && [ -n "$3" ] || usage
	stamp "$2" "$3"
	;;
build)
	[ $# -eq 7 ] && [ -n "$2" ] && [ -n "$3" ] && [ -n "$4" ] && [ -n "$5" ] && [ -n "$6" ] && [ -n "$7" ] || usage
	build "$2" "$3" "$4" "$5" "$6" "$7"
	;;
*)
	usage
	;;
esac
