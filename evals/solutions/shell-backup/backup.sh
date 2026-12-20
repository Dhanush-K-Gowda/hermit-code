#!/bin/bash
set -e
src=$1
dst=$2
[ -d "$src" ] || { echo "no such source: $src" >&2; exit 1; }
mkdir -p "$dst"
for f in "$src"/*; do
  [ -e "$f" ] || continue
  cp "$f" "$dst/"
done
