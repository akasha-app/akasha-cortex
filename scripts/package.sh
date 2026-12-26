#!/usr/bin/env bash
set -euo pipefail
umask 022
tag=${1:?expected a vX.Y.Z tag}
[[ $tag == v* ]] || { echo "Expected a v-prefixed tag" >&2; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -R Cargo.toml Cargo.lock crates src skills "$work/"
perl scripts/stamp-version.pl "${tag#v}" "$work"

target=$(rustc -vV | awk '/^host:/ {print $2}')
name=akasha-cortex-$tag-$target
if [[ -z ${ORT_LIB_PATH:-} ]]; then
  ORT_LIB_PATH=$(bash scripts/fetch-runtime.sh)
fi
export ORT_LIB_PATH ORT_PREFER_DYNAMIC_LINK=0
cargo build --release --locked --features local-search --bin akasha-cortex \
  --manifest-path "$work/Cargo.toml" --target-dir "$PWD/target"
dir=$work/$name
mkdir -p "$dir/onnxruntime" dist
cp notices/* "$ORT_LIB_PATH"/{LICENSE,ThirdPartyNotices.txt} "$dir/onnxruntime/"
cp target/release/akasha-cortex LICENSE README.md "$dir/"
cp -R skills docs "$dir/"
case "$target" in
  *-apple-darwin) deps=$(otool -L "$dir/akasha-cortex") ;;
  *-linux-gnu) deps=$(readelf -d "$dir/akasha-cortex") ;;
  *) exit 1 ;;
esac
if grep -qi 'libonnxruntime' <<<"$deps"; then
  echo "Unexpected shared ONNX Runtime dependency" >&2
  exit 1
fi
archive=dist/$name.tar.gz
COPYFILE_DISABLE=1 tar -czf "$archive" -C "$work" "$name"

mkdir "$work/check"
tar -xzf "$archive" -C "$work/check"
cd "$work/check/$name"
export AKASHA_DIR="$work/data"
unset CORTEX_MODEL ORT_DYLIB_PATH CORTEX_IPADIC
test "$(./akasha-cortex --version)" = "akasha-cortex ${tag#v}"
./akasha-cortex install skills "$work/skills-check"
for name in akasha-cortex akasha-cortex-dream; do
  cmp "skills/$name/SKILL.md" "$work/skills-check/$name/SKILL.md"
done
echo '{"changes":[{"op":"add","id":"a","text":"Frost uses reed stock."}]}' | ./akasha-cortex mutate
echo '{"query":"Frost"}' | ./akasha-cortex recall | grep -F 'Frost uses reed stock.'
