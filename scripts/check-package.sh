#!/usr/bin/env bash
# Starts the binary of a packed archive, so a release never carries one that
# was not started once.
set -euo pipefail
archive=${1:?expected an archive built for this machine}
tag=${2:?expected the vX.Y.Z tag it was built for}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
tar -xzf "$archive" -C "$work"
cd "$work/$(basename "$archive" .tar.gz)"
export AKASHA_DIR="$work/data"
unset CORTEX_MODEL ORT_DYLIB_PATH CORTEX_IPADIC
test "$(./akasha-cortex --version)" = "akasha-cortex ${tag#v}"
./akasha-cortex install skills "$work/skills-check"
for name in akasha-cortex akasha-cortex-dream; do
  cmp "skills/$name/SKILL.md" "$work/skills-check/$name/SKILL.md"
done
echo '{"changes":[{"op":"add","id":"a","text":"Frost uses reed stock."}]}' | ./akasha-cortex mutate
echo '{"query":"Frost"}' | ./akasha-cortex recall | grep -F 'Frost uses reed stock.'
