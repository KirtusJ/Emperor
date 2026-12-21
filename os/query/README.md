# A monitor edit that changes ten relative displacements

A 16-byte addition lets the [page monitor](../README.md) report its index and rolling value when it receives `?`. The monitor echoes the key, prints two uppercase hexadecimal digits per byte in that order, then prints a space. The command leaves both registers and the page unchanged at the next keyboard request.

**Result.** The ordinary display check detected six of ten single-field reversions. A stack guard stopped a seventh before the next keyboard request. In a separate observation this variant also printed the wrong number of digits. The other three added an unobservable jump under the stated model. The closure check rejected only the variant that hit the guard. It identified a stack error, but this experiment gives no example of a consequential error that only the static check could find.

[Plan](PLAN.md) · [Shared source](query.s) · [Hand encoding](hand.hex) · [Trial receipts](outcomes.tsv) · [Reproduction](#reproduce) · [Reading study](reading/PLAN.md)

## Two encodings of one design

The [plan](https://github.com/KirtusJ/Emperor/blob/177afbd49e64a8f62538dc0944f78e54cced0238/os/query/PLAN.md) preceded the insert. One contributor wrote the assembly listing, then supplied byte values without seeing the assembler output. A separate operator assembled the listing and withheld both results and fault sites. The first comparison of the two files agreed at all 512 positions. No correction to either was needed.

An earlier check of the **listing** stopped before comparison because the decoder printed `jne` for `jnz`. The check now recognizes that alias only for opcode 75h. See [Intel SDM, Volume 2A, Jcc](https://cdrdv2-public.intel.com/929353/253666-093-sdm-vol-2a.pdf#page=617). The [assembly check](assemble.py) requires a 32-bit little-endian relocatable ELF object for i386, a single allocated code section, no pending relocations, known symbol positions and the intended field targets. An independent flat extraction must agree. Both tools use LLVM components.

| Property | Result |
|---|---|
| Live instructions | 96 in 199 bytes, followed by 311 zero bytes and `55 AA` |
| SHA-256 of sector | `1b6927f345fe3504de63edfd7f3b866982bbd1c0564bd23c4070d4d26f313a47` |
| New interval | [100, 116) measured in decimal bytes from sector start |
| Model change | Only `88 F0` and `88 D0` added to the 199-byte profile. Both write AL. The original profile continues to reject them. |
| Baseline transfers | 27 total. 16 retain their displacement. The branch at 80 intentionally selects the insert. Ten inherit the same logical target with a different displacement. |

The assembly listing was the common design artifact. The result says little about working from raw bytes alone or about hand encoding speed. The original [183-byte program](../pbos.bin) and its receipt remain unchanged. Neither of these real-mode programs belongs to the [x86-64 predicate language](../../languages/x86-64/README.md).

## What a missed adjustment changes

Restore one old displacement at a time. Positions below are decimal offsets of the **original** transfer, before insertion. The correct and stale targets are in the new program. Each behavior column counts runs that failed to match or were interrupted, out of 1,104 in that column. Controls remove every `?`, including one that can arise in the 256-way sweep. Each row includes two entry aliases and two initial RAM fills. These are designed cases, including repeats.

| Original site | Correct → stale target | Full | Control | Structural result |
|---:|---:|---:|---:|---|
| 24 | 189 → 173 | 1,104 | 1,104 | Closed |
| 35 | 189 → 173 | 16 | 16 | Closed |
| 40 | 189 → 173 | 16 | 16 | Closed |
| 53 | 189 → 173 | 1,104 | 1,096 | Closed |
| 90 | 173 → 157 | 32 interrupted | 32 interrupted | Rejected at 189 |
| 95 | 189 → 173 | 1,100 | 48 | Closed |
| 114 | 27 → 43 | 0 | 0 | Closed |
| 118 | 27 → 43 | 0 | 0 | Closed |
| 126 | 27 → 43 | 0 | 0 | Closed |
| 155 | 93 → 109 | 44 | 44 | Closed |

The [behavior experiment](trials.py) compares every service boundary against two transcriptions of the key table and one extension for the new command. It checks incremental text including spaces, the page, the register pair and service conventions. Of 25,392 runs, 1,104 concern only the old program. The other 24,288 cover the successor and the ten reversions. There were 234,620 observed waits of 234,860 scheduled. All 240 missing waits were in the 64 guard interruptions. There were no timeouts, engine faults or unsupported services. The first all-complete assertion failed. The receipts retain the missing observations. Replay distinguishes reaching every wait from matching the expected behavior. Use `--require-complete` to reproduce that stricter failure.

For site 53, 96 runs reached their final wait with the wrong count of page stores. That reversion changed the output, the register pair and sometimes the page. None of the six variants with a mismatch at a completed wait required access to a hidden register to detect the error. Divergence after the first `?` with a matching control occurred in 1,052 full trials at site 95 and eight at site 53. Both also failed some query-free controls, so these are not defects exclusive to the new command.

### A call into the summation loop

At site 90 the stale call enters at 157. The old return address remains on the stack when execution reaches the keyboard. The primary observer stops on a two-byte write 12 bytes below the initial SP, beyond the ten bytes allowed for program stack use before an interrupt. The closure test independently rejects a push with five words already present. The unobserved waits are never scored as matching.

The [secondary observation](follow.py) extends only the emulator's observation region by two bytes. It stops on entry to the next keyboard request and does not return from that request. All 64 affected trials had a text mismatch, a two-byte unbalanced stack and a peak of 18 bytes including the architectural six-byte interrupt frame. For `/` alone the correct bytes were `/00 `, while the variant emitted `/DEAD `. The value DEADh comes from the stub's choice for SI. The four-digit width and unmatched return address are the more informative differences. Neither the stale bytes nor any other changed variant went to a firmware test.

### Three silent detours

At new sites 130, 134 and 142, restoring the old field redirects a taken edge from 27 to 43. The two bytes at 43 are `EB EE`, a short unconditional jump to 27. It has no modeled side effect other than changing the instruction pointer. A path that took the affected edge now includes one extra jump. Other paths are unchanged.

[Detour.lean](Detour.lean) proves, for an arbitrary common transition relation and visible event type, that the same finite traces connect equal endpoints away from 43 in either model. It also checks the seven signed displacement calculations. [The graph test](graph.py) checks the literal byte pairs. The link from x86 behavior to the silent-step assumptions is manual. Instruction traces, timing, asynchronous events, reads of the code and file identity can distinguish the variants. Exact comparison against an independently known correct file detects all ten.

## Independent observations

The [gate](gate.rs) uses the [same abstract domain](../invariant/README.md) with a separately selected grammar. The successor has 235 reachable abstract states, 248 edges and a peak of 16 bytes including architectural interrupt entry. Under each entry alias a stream of 31,419 post-entry dispatches visited all these states and edges while the observer checked modeled register and stack facts. This is coverage of the abstraction. It does not quantify over concrete machines.

The [layout census](layout.py) also reproduces a separate count fixed before the comparison. For all 89 original instruction starts and the end of live code, consider insertions of 1 through 17 bytes. Include the five startup instruction sites in this count even though actual edits there were forbidden. Map the old source and old destination forward independently, shifting each offset at or after the insertion. All 41,310 resulting displacement calculations fit the existing width. In 30,260 cases no change is needed. Keeping stale bytes in the rest lands at another old instruction boundary 4,436 times, inside an old instruction 4,821 times and in the insert 1,793 times. This geometry alone says nothing about the resulting program's behavior.

Only the exact successor passed to the separate [firmware comparison](boot.py). The four [system and video ROM pairs](../Firmware.md) on the full read-only floppy in QEMU 11.1.0 each matched the page and text after startup and 24 input characters. The code and interrupt vectors were sampled as well. Text comparisons trim the right edge. A final `X` makes the last output space observable.

```text
>12:A5.?13A5 12:/A5 ?1312 =00A5 FF:7.?00F7 /00 ?01F7 ?01F7 =019C X
```

## Reproduce

Run from the Emperor root in a POSIX shell with the [pinned Splendida checkout](https://github.com/KirtusJ/Splendida/tree/54c97ec61a857ef7690fcfcaf8b48d64bbbb2385) at `../Splendida`. Only the local Rust tools are executable in the first step. The sector stays input data.

```sh
set -eu
work=$(mktemp -d)
rustc --edition=2021 -O -Dwarnings -Coverflow-checks=yes --crate-name splendida \
  --crate-type rlib ../Splendida/src/lib.rs -o "$work/libsplendida.rlib"
rustc --edition=2021 -O -Dwarnings -Coverflow-checks=yes \
  --extern "splendida=$work/libsplendida.rlib" os/query/gate.rs -o "$work/gate"
python3 -IBSO os/query/smoke.py "$work/gate"
```

The extended checks used Python 3.14, pyelftools 0.33, Capstone 5.0.9 (binding reports 5.0.7), Unicorn 2.1.4, Clang 15.0.1, LLVM objcopy 23.1.5 and Lean 4.19. Set `CLANG` or `OBJCOPY` to the corresponding tool path when needed. The default copy tool is `rust-objcopy`. Use a fresh output directory. The full scheduled suite can take several minutes.

```sh
python3 -BO os/query/assemble.py
python3 -BO os/query/layout.py --save "$work/layout.tsv"
python3 -BO os/query/graph.py "$work/gate"
python3 -BO os/query/trials.py --save "$work/events.tsv"
python3 -BO os/query/follow.py
lean os/query/Detour.lean
```

The [receipt file](outcomes.tsv) contains one SHA-256 per specimen over its ASCII event rows with LF endings, without the header. Offsets for `text`, `page` and `state` are the first differing wait, starting at zero. A value of −1 means no mismatch in the observed portion. Check status and coverage as well. The full TSV including the header hashed to `0b93562e63ffba9a5a0f6806789fb80ca60100745f8a9be798c14e184ef39ccb`.

For the optional hardware emulation set `QEMU` and `QEMU_ROM` as in [the firmware instructions](../Firmware.md) and supply the directory with the other pinned ROMs.

```sh
python3 -BO os/query/boot.py "$work/gate" path/to/other-roms
```

The [reading study](reading/README.md) asks a separate question about this same sector. How well could a reader describe the program from a dump, a listing or a note? Twenty-nine of thirty responses reproduced a short output stream. Seven contradicted the stack calculation.

These results support keeping file identity, the static property and the key contract separate. The next decision is whether to pay for another model rule. On these data we have no reason to expand this monitor's grammar again.
