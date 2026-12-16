#!/usr/bin/env bash
# Explicit download only. Cortex itself never fetches assets.
set -euo pipefail
umask 077
root=${AKASHA_DATA-"$HOME/.local/share/akasha"}
parent=$root/cortex/models
dest=$parent/multilingual-e5-small-int8
url=https://huggingface.co/Xenova/multilingual-e5-small/resolve/761b726dd34fb83930e26aab4e9ac3899aa1fa78

verify() (
  cd "$1"
  shasum -a 256 -c - <<'EOF'
4d24e2bc01a447951524466ef533e52944bf48509e6552810bcee1a2711cb02c  model.onnx
0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39  tokenizer.json
EOF
)

[[ $# == 0 && $root == /* && ! -L $root && ! -L $root/cortex && ! -L $parent && ! -L $dest ]] ||
  { echo "Expected a trusted absolute data root and no arguments" >&2; exit 1; }
if [[ -e $dest ]]; then
  verify "$dest"
  exit 0
fi
mkdir -p "$parent"
stage=$(mktemp -d "$parent/.install.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
curl -fsSL --proto '=https' "$url/onnx/model_int8.onnx" -o "$stage/model.onnx"
curl -fsSL --proto '=https' "$url/tokenizer.json" -o "$stage/tokenizer.json"
verify "$stage"
mv "$stage" "$dest"
