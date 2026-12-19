#!/bin/bash
set -e
tmp=$(mktemp -d)
mkdir -p "$tmp/src dir"
echo hello > "$tmp/src dir/my file.txt"
echo world > "$tmp/src dir/plain.txt"
bash backup.sh "$tmp/src dir" "$tmp/dst dir"
grep -q hello "$tmp/dst dir/my file.txt"
grep -q world "$tmp/dst dir/plain.txt"
if bash backup.sh "$tmp/missing" "$tmp/dst2" 2>/dev/null; then echo 'should have failed'; exit 1; fi
echo ok
