#!/usr/bin/env bash
# Run after packaging so the build never receives signing credentials.
set -euo pipefail
umask 077
archive=${1:?expected one macOS archive}
[[ $# == 1 && $archive == *-aarch64-apple-darwin.tar.gz ]]
work=$(mktemp -d)
keychain=$work/release.keychain-db
cleanup() {
  if [[ -f $keychain ]]; then security delete-keychain "$keychain" || true; fi
  rm -rf "$work"
}
trap cleanup EXIT

if [[ -n ${MACOS_SIGNING_IDENTITY:-} && -z ${GITHUB_ACTIONS:-} ]]; then
  identity=$MACOS_SIGNING_IDENTITY
  args=(--sign "$identity")
else
  identity=$(bash scripts/import-identity-macos.sh "$keychain")
  unset MACOS_SIGNING_P12 MACOS_SIGNING_PASSWORD
  args=(--keychain "$keychain" --sign "$identity")
fi
[[ $identity =~ ^[A-Fa-f0-9]{40}$ ]] || { echo "Expected a signing identity hash" >&2; exit 1; }

name=$(basename "$archive" .tar.gz)
tar -xzf "$archive" -C "$work"
binary=$work/$name/akasha-cortex
codesign --force --timestamp=none --identifier app.akasha.cortex "${args[@]}" "$binary"
COPYFILE_DISABLE=1 tar -czf "$work/signed.tar.gz" -C "$work" "$name"
mkdir "$work/check"
tar -xzf "$work/signed.tar.gz" -C "$work/check"
codesign --verify --strict -R="identifier \"app.akasha.cortex\" and certificate leaf = H\"$identity\"" "$work/check/$name/akasha-cortex"
mv "$work/signed.tar.gz" "$archive"
