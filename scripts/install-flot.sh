#!/usr/bin/env bash
# Install the flot release $VERSION for this runner and put it on PATH,
# after checking its checksum and its build provenance attestation from
# this repository's release workflow. Both actions run it.
set -euo pipefail
case "$RUNNER_OS-$RUNNER_ARCH" in
  Linux-X64) target=x86_64-unknown-linux-musl ;;
  Linux-ARM64) target=aarch64-unknown-linux-musl ;;
  macOS-X64) target=x86_64-apple-darwin ;;
  macOS-ARM64) target=aarch64-apple-darwin ;;
  Windows-X64) target=x86_64-pc-windows-msvc ;;
  *) echo "::error::flot has no release binary for $RUNNER_OS $RUNNER_ARCH"; exit 1 ;;
esac
name="flot-v${VERSION}-${target}"
case "$target" in *windows*) archive="$name.zip" ;; *) archive="$name.tar.gz" ;; esac
dir="$RUNNER_TEMP/flot-install"
mkdir -p "$dir"
cd "$dir"
base="https://github.com/tobilife/flot/releases/download/v${VERSION}"
curl -fsSL -o "$archive" "$base/$archive"
curl -fsSL -o "$archive.sha256" "$base/$archive.sha256"
if command -v sha256sum >/dev/null; then sha256sum -c "$archive.sha256"; else shasum -a 256 -c "$archive.sha256"; fi
# The checksum comes from the same place as the archive; the
# attestation is signed by this repository's release workflow for
# the version's tag.
if ! gh attestation verify "$archive" --repo tobilife/flot \
  --signer-workflow tobilife/flot/.github/workflows/release.yml \
  --source-ref "refs/tags/v${VERSION}" --deny-self-hosted-runners; then
  echo "::error::flot ${VERSION} has no build provenance attestation from tobilife/flot's release workflow for v${VERSION}; releases have one from 0.2.4 on"
  exit 1
fi
case "$archive" in *.zip) unzip -q "$archive" ;; *) tar xzf "$archive" ;; esac
echo "$dir/$name" >> "$GITHUB_PATH"
