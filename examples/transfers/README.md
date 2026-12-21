# A binary export and its interpretation

[The log](../../review/readings.tsv) records completed transfers. We exported its three size columns in order for a replay experiment. The binary contains 48 records of 12 bytes each. Offsets 0, 4 and 8 hold unsigned little-endian 32-bit integers. They give response bytes, normalized characters and bytes returned to the guest, respectively. The guest received 141,802 bytes in total. The first largest transfer was number 7, counting from one. Repeated transfers count separately.

The [optional note](comments/sizes.bin.md) sits outside [the delivery](files). Neither the reader nor the comparison uses it. The receiver chooses the layout from the export task. The reader only describes what it assumed. Checking its width cannot discover a swapped column or a different unit.

## Reproduce the export

From the repository root in Bash with Python 3.11+, Rust and GNU tools, run the following on a stationary local checkout containing only ordinary files in the delivery directory.

```bash
set -euo pipefail
work=$(mktemp -d)
python3 -IBSO examples/transfers/export.py review/readings.tsv "$work/expected"
rustc --edition 2021 -D warnings examples/transfers/read.rs -o "$work/read"
cd examples/transfers/files
cmp -- "$work/expected" sizes.bin
sha256sum --check --strict ../SHA256SUMS
find . -type f -printf '%P\0' | LC_ALL=C sort -z | xargs -0 -r sha256sum -b -- > "$work/list"
cmp -- ../SHA256SUMS "$work/list"
"$work/read" sizes.bin
```

Here the checkout supplies a known example of an expected list. For another delivery retain that list independently. A list sent by the author can be internally consistent with a different directory. Use an isolated trusted environment and paths. The commands count regular files, including newly added ones. They ignore permissions and empty directories. They assume no links, special files, name changes or concurrent writes. The [inventory comparison](https://github.com/KirtusJ/Emperor/blob/4ef618ca0cabf5a01e177d0f4ffd23f09a631f2b/review/controls/README.md) explains why Emperor has no separate inventory utility.

## Continuation experiment

[The task, scripts and observations](https://github.com/KirtusJ/Emperor/blob/4ef618ca0cabf5a01e177d0f4ffd23f09a631f2b/review/continuation.md) preserve the five conditions. Across three configurations, ordinary prose, identical prose at a mirror path, the reader's report, and the mirror plus report each yielded three scripts. All twelve passed the selected valid inputs and rejection cases. Without a layout, two responses asked for it and the third attempt produced no usable answer. There was no observed advantage for requiring mirrored files.

## Rebuilding the Rust reader

On Windows x86-64 with Rust 1.100.1 (GNU target), two fresh optimized builds produced 5,057,814 bytes each. Their first differences were in the PE timestamp and checksum fields at offsets 136 and 216. On this host `rustc --edition=2021 -Dwarnings -O -Clink-arg=-Wl,--no-insert-timestamp read.rs -o read.exe` in two fresh directories gave identical bytes with SHA-256 `174ffb49e7abb18ed1a0b53dd02e623ce1b5b67267e11522c568c401816db6ed`. Changing a report label changed the executable. Editing the external note left it unchanged.

This check is local to the tested configuration. The [linker options](https://sourceware.org/binutils/docs/ld/Options.html), [PE layout](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format) and [build paths](https://reproducible-builds.org/docs/build-path/) explain why two builds may differ. Equal binaries alone cannot identify the comments, input history or machine used.
