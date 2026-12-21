# Two whitespace counters for source review

[Task](QUESTION.md) · [Prior transfer criteria](../STUDY.md) · [Run the reader](../README.md) · [Tests](compare.py)

A reviewer deciding whether to reject a **complete line** can use either policy. A reviewer showing counts for two Git flags should use the second. A repair tool needs additional information.

| Policy | Stored bytes | States | Lower-bound certificate | Output on a prefix |
|---|---:|---:|---:|---|
| [Occurrences](events.ft01) | 125 | 5 | [18 bytes](events.sl01) | Each space to tab transition in the initial indentation, plus each LF with a trailing blank |
| [Flags](diagnostics.ft01) | 149 | 6 | [30 bytes](diagnostics.sl01) | At most one indentation event per line confirmed by a subsequent nonblank before LF, plus each LF with a trailing blank |

The same four programs implement both. A blank is space, horizontal tab or CR. Only spaces and tabs belong to the indentation. CR terminates indentation without starting a new line. The first counter can emit while the second still cannot tell whether the entire indentation will be trailing whitespace.

## A failed equivalence

The proposed equivalence to the two Git flags failed. The [Git 2.55 implementation](https://github.com/git/git/blob/v2.55.0/ws.c#L144-L206) ignores the trailing whitespace when scanning indentation. Its [byte classes](https://github.com/git/git/blob/v2.55.0/ctype.c) and [configuration](https://git-scm.com/docs/git-config#Documentation/git-config.txt-corewhitespace) matter. Multiple hits of a particular rule still set only one bit.

| Input bytes | Occurrences | Flags |
|---|---:|---:|
| space HT LF | 2 | 1 |
| space HT space HT X LF | 2 | 1 |
| space HT X space LF | 2 | 2 |
| CR space HT X LF | 0 | 0 |
| X CR LF | 1 | 1 |
| space HT with no LF yet | 1 | 0 |

Both reset at LF. For every k ≥ 1, k copies of space HT followed by LF give k+1 occurrences but just one flag. Neither count specifies a deletion. Eight spaces before LF give one trailing event. Deleting the LF would change the line structure.

The comparison used actual [Git diff](https://git-scm.com/docs/git-diff) in text mode with no external diff, text conversion or user configuration. All lines were additions. The two selected flags were `blank-at-eol` and `space-before-tab`. The test disabled the EOF rule and CR exemption and appended a clean sentinel. It does not cover file attributes, binary detection, patch parsing, unterminated final lines or a production Git hook.

## Transfer cost

The [Emperor](https://github.com/KirtusJ/Emperor/tree/b732fa286a0dbcc2fd234a9d84d63a27c5e4fbe2/languages/x86-64/fold/packed) and [Splendida](https://github.com/KirtusJ/Splendida/tree/fdeefa9812a6b6262f88d3b6ce31890731db91e5) baselines were fixed before opening the independent task. The profile, checker, data encoder, linked leaves, kernel replayers and state prover stayed fixed. The two FT01 descriptions, certificates, comparisons and requirement proofs are new. The application was chosen by a collaborator familiar with the class of small machines. This is a transfer within that class.

| Elapsed session time from opening | Observable milestone |
|---:|---|
| 0:54 | Quoting error in the first driver, no acceptance |
| 0:58 | First occurrence table checked on both layouts and conventions, sample reads on Windows, five-state bound |
| 1:09 | Git contradicted the proposed correspondence |
| 1:15 | Separate six-state table checked, same programs |
| 2:12 | Eight packed receipts and two state receipts checked through the kernel |
| 2:21 | Full Git fixture and native comparison passed |
| 6:51 | Lean accepted the line formulas and equality of reject decisions |
| 7:18 | Lean accepted the unbounded count gap |
| 8:20 | Lean accepted the modeled return-value theorem |

Times are observed wall intervals, including overlapping work, startup and waits. They exclude the earlier 16 min 28 s interval from starting the packed study to fixing its baselines, the existing fold and proof libraries, later documentation and CI. They are not estimates of human engineering hours. A mistake in the first invariant allowed a preceding space with no preceding whitespace. The finite obligation rejected that case. The proof now establishes the missing implication at every prefix. Later elaboration errors concerned the empty case and list membership.

On 22,355 complete lines (169,521 input bytes) the Windows x64 reader and both packed layouts agreed with their respective oracles. The set contains every word of length 0 to 7 over space, HT, CR and X, then each of 255 non-LF bytes alone and between two space-HT pairs. Repetitions are intentional. Git 2.55.0.windows.5 returned 18,506 selected flags on 17,240 lines. The occurrence count was 19,565. Counts differed on 894 lines. The test checks Git's individual flags and the policy's running totals. It also checks refusal with a different policy, exact constants and equality of the table files to the Lean literals.

## What is proved

* [Lines](Lines.lean) parses the two literal tables, checks each byte class and establishes the state transition laws. [LineProof](LineProof.lean) inducts over a reversed line body. It proves both prefix formulas, the completed outputs, equality of zero decisions and an unbounded gap in mathematical counts. A single native call still has a 32-bit length limit.
* [Wire](Wire.lean) applies [Splendida's packed theorem](https://github.com/KirtusJ/Splendida/blob/fdeefa9812a6b6262f88d3b6ce31890731db91e5/proof/lean/Splendida/PackedProof.lean) to each policy separately. For accepted bytes and immutable memory supplying the stated data and a complete line, the modeled loop returns the indicated count and zero carry. Instruction effects, memory, linkage and ABI assumptions remain. This does not prove the Git executable, the Rust implementation or an arbitrary processor.
* The [lower bounds](https://github.com/KirtusJ/Splendida/blob/fdeefa9812a6b6262f88d3b6ce31890731db91e5/docs/states.md) apply to computing the respective exact prefix counts, even with access to position and cumulative count. They do not assert that the same number of states is needed for rejection alone.

## Replay

Start in the [parent directory](../README.md) after following its build commands. Run the next commands in the same shell. The first comparison requires Python 3 and Git with English diagnostics. The last three builds use Lean 4.19.0 and the pinned proof library. The temporary build directory should be empty of previous Lean products.

```sh
cargo build --manifest-path "$s/Cargo.toml" --offline --release --locked --bin splendida-states
small="$s/target/release/splendida-states"
python3 -IBSO whitespace/compare.py "$type" "$tool" "$small" "$out/reader"
(
  cd "$s/proof/lean"
  lake build Splendida.PackedProof
)
lib=$(cd "$s/proof/lean/.lake/build/lib/lean" && pwd)
(
  cd whitespace
  export LEAN_PATH="$lib:$out"
  lean -s 64000 -o "$out/Lines.olean" Lines.lean
  lean -s 64000 -o "$out/LineProof.olean" LineProof.lean
  lean -s 64000 Wire.lean
)
```

For optional per-instance kernel replay, use [the packed receipt procedure](https://github.com/KirtusJ/Splendida/blob/fdeefa9812a6b6262f88d3b6ce31890731db91e5/docs/packed.md) with each table and the corresponding derived bytes. Across the eight separate packed runs, measured command durations were 4.87–5.91 seconds and sampled aggregate resident memory of each process tree peaked at 1,194–1,292 MiB rounded to whole MiB. Shared pages can be counted repeatedly and short peaks can escape sampling. Replaying these receipts on every read is unnecessary for an immutable checked binding.
