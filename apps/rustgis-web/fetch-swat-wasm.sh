#!/bin/sh
# Puts the SWAT+ engine's WebAssembly module beside a built web app, so the browser can run SWAT+
# projects (RustGIS-SwatPlus, `swat.run`). Run it after `trunk build`, with the build's folder:
#
#   sh apps/rustgis-web/fetch-swat-wasm.sh dist/web
#
# It downloads the swatplus-rust release RustGIS-SwatPlus was tested with
# (rustgis_swat_run::RELEASE), checks the module against the SHA-256 pinned in the code
# (rustgis_swat_run::web::MODULE_SHA256), and writes swat/swat_wasm.wasm (web::MODULE) with the
# release's LICENSE and NOTICE and a SOURCE.txt saying where its source is.
#
# The engine is LGPL-2.1 and RustGIS-SwatPlus Apache-2.0: the module is published beside the app
# and loaded by the page at run time, never linked into the app (swatplus-rust's decision K11).
# A build without it still works; the app then says the engine isn't on the site.
set -eu

RELEASE=1.2.0
SHA256=690179906759107f46b9bc8498576da79f1ad94b3ed76068f2aebbd530290026
REPO=andriyanto/swatplus-rust

dist=${1:?give the built web app folder, e.g. dist/web}
[ -d "$dist" ] || { echo "fetch-swat-wasm: $dist is not a folder" >&2; exit 1; }

sum() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d' ' -f1
  else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
name=swat-wasm-v$RELEASE
url=https://github.com/$REPO/releases/download/v$RELEASE/$name.tar.gz
echo "fetch-swat-wasm: $url"
curl -sSfL --retry 3 -o "$work/$name.tar.gz" "$url"
tar -xzf "$work/$name.tar.gz" -C "$work"

got=$(sum "$work/$name/swat_wasm.wasm")
if [ "$got" != "$SHA256" ]; then
  echo "fetch-swat-wasm: swat_wasm.wasm has SHA-256 $got, not the pinned $SHA256" >&2
  exit 1
fi

# The page loads swat/swat_wasm.wasm from its own address.
mkdir -p "$dist/swat"
cp "$work/$name/swat_wasm.wasm" "$dist/swat/swat_wasm.wasm"
cp "$work/$name/LICENSE" "$dist/swat/LICENSE"
cp "$work/$name/NOTICE" "$dist/swat/NOTICE"
cat > "$dist/swat/SOURCE.txt" <<EOF
swat_wasm.wasm is the WebAssembly module of swatplus-rust $RELEASE, a translation of SWAT+ to Rust,
licensed under the GNU Lesser General Public License 2.1 (LICENSE; NOTICE says what it derives from).

Source: https://github.com/$REPO/tree/v$RELEASE
Release: https://github.com/$REPO/releases/tag/v$RELEASE
SHA-256 of swat_wasm.wasm: $SHA256

RustGIS-SwatPlus loads it in the browser to run SWAT+ projects; it is not part of RustGIS-SwatPlus.
EOF
echo "fetch-swat-wasm: wrote $dist/swat/swat_wasm.wasm (swatplus-rust $RELEASE)"
