#!/usr/bin/env bash
# Repeats this audit in small. usage: run.sh SPLENDIDA [FACTOR]   Needs rustc on Linux x86-64, and Unicorn for monitor.py
set -euo pipefail
peer=$(cd "$1" && pwd); k=${2:-1}; cd "$(dirname "$0")"; out=$(mktemp -d); trap 'rm -rf "$out"' EXIT
build() { rustc --edition 2021 -O -Dwarnings -C overflow-checks=yes "$@"; }
build --crate-name emperor_fold --crate-type rlib ../../languages/x86-64/fold/src/lib.rs -o "$out/libemperor_fold.rlib"
build --crate-name splendida --crate-type rlib "$peer/src/lib.rs" -o "$out/libsplendida.rlib"
for p in loops tables receivers; do build --extern emperor_fold="$out/libemperor_fold.rlib" --extern splendida="$out/libsplendida.rlib" $p.rs -o "$out/$p"; done
"$out/loops" 1 $((300 * k)) $((3 * k))
"$out/loops" 1 40 fault
"$out/tables" 1 $((60 * k))
"$out/receivers" 1 $((60 * k)) "$k"
python3 -I monitor.py $((3000 * k))
