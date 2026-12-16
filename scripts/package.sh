#!/usr/bin/env bash
set -euo pipefail
umask 022
tag=${1:?expected a vX.Y.Z tag}
[[ $tag == v* ]] || { echo "Expected a v-prefixed tag" >&2; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -R Cargo.toml Cargo.lock crates src "$work/"
perl scripts/stamp-version.pl "${tag#v}" "$work"

target=$(rustc -vV | awk '/^host:/ {print $2}')
name=akasha-cortex-$tag-$target
cargo build --release --locked --features local-search --bin akasha-cortex \
  --manifest-path "$work/Cargo.toml" --target-dir "$PWD/target"
dir=$work/$name
mkdir -p "$dir/scripts" dist
cp target/release/akasha-cortex LICENSE README.md "$dir/"
cp scripts/install-model.sh "$dir/scripts/"
cp -R skills docs "$dir/"
archive=dist/$name.tar.gz
COPYFILE_DISABLE=1 tar -czf "$archive" -C "$work" "$name"

mkdir "$work/check"
tar -xzf "$archive" -C "$work/check"
cd "$work/check/$name"
export AKASHA_DATA="$work/data"
unset CORTEX_MODEL ORT_DYLIB_PATH CORTEX_IPADIC
test "$(./akasha-cortex --version)" = "akasha-cortex ${tag#v}"
test -s skills/akasha-cortex/SKILL.md
test -s skills/akasha-cortex-dream/SKILL.md
printf 'Frost uses reed stock.\n' | ./akasha-cortex fragment - | ./akasha-cortex mutate
echo '{"cue":"Frost"}' | ./akasha-cortex recall | grep -F 'Frost uses reed stock.'
