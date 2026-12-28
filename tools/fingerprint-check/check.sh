#!/bin/bash
# The fingerprint client of Glove against the real fprintd, with both kinds of virtual reader.
# See reader.sh for what it needs.
set -eu
cd "$(dirname "$0")/../.."
cargo test -q -p glove-fingerprint --test virtual_reader --no-run
r=tools/fingerprint-check/reader.sh; fail=0
for kind in one storage; do
    T=$(mktemp -d)
    "$r" up "$T" "$kind"
    echo "== $kind"
    (. "$T/env"; cargo test -q -p glove-fingerprint --test virtual_reader -- --ignored) || fail=1
    "$r" down "$T"; rm -rf "$T"
done
exit $fail
