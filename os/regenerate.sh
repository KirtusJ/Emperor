#!/bin/sh
# Trusted checkout only. This script never executes a sector or reads a note.
set -eu
cd "$(dirname "$0")"
work=$(mktemp -d)
trap 'rm -f "$work/monitor.o" "$work/control.o" "$work/monitor.bin" "$work/control.bin"; rmdir "$work"' EXIT
for name in monitor control
do
  as --32 "reference/$name.s" -o "$work/$name.o"
  objcopy -O binary -j .text "$work/$name.o" "$work/$name.bin"
done
cmp -- "$work/monitor.bin" pbos.bin
python3 -B -S receipt.py
python3 -B -S -c 'from machine import Control
from pathlib import Path
from receipt import require
import sys
require(Control.contents() == Path(sys.argv[1]).read_bytes(), "control differs")' "$work/control.bin"
sha256sum -b pbos.bin
