# Candidate separator count for a mail archive

Count lines whose first five bytes are exactly `46 72 6F 6D 20` (ASCII `From `). Start before the first byte. Only LF starts another line. Include a last unterminated line. Keep NUL, a leading BOM, CR and all non-ASCII bytes unchanged. No locale matching. A malformed sender, missing date or empty suffix after the space still counts. Neither `>From ` nor a later `From ` on the same line counts. All byte sequences are legal.

This is an archive inventory heuristic. [RFC 4155](https://www.rfc-editor.org/rfc/rfc4155.html) documents differing mbox formats and separator escaping. Verifying an entire separator or extracting messages is outside the requirement. Use [GNU grep](https://man7.org/linux/man-pages/man1/grep.1.html) in the C locale with `-a -c '^From '` as the external comparator, adding `-U` for raw input on systems with text translation. Status 1 with a zero count is legitimate.

## Acceptance

A separate participant selected this task after the scalar-count workload was known. The proposal was held unread while the [Emperor profile](https://github.com/KirtusJ/Emperor/tree/3ddf44842cf40ab628ddf69b594f6fb3ea3fd526/languages/x86-64/fold) and [Splendida verifier](https://github.com/KirtusJ/Splendida/tree/d76af5af876d1e7447d71d0b944a60e5afd4fa5e) were fixed. The request allowed at most eight states, one event per byte and ordered chunks, and excluded several previous counters. It included a six-state specification and the pair below. The application author knew the eligible profile before opening the task. This is a selected transfer case, without random sampling. The following record precedes writing the implementation and follows initial design reasoning.

States 0 through 4 mean at line start, or having matched one through four consecutive bytes at the start. State 5 is the rest of a line. An LF resets every state to 0. A matching byte advances the prefix, with only the final space generating an event. Every other byte goes to 5. There is no end adjustment. A caller may stop after any prefix. Correct continuation from **each** possible state is required. A bulk count result alone is insufficient.

```text
note\nFro|m sender\n  => 1
not\neFro|m sender\n  => 0
```

Here `\n` denotes one LF and `|` marks the split. The left parts have identical byte histograms and the same trailing three letters.

Try the frozen profile without new checker rules. Record any extension separately. Exercise the pair at every split, invalid separators, binary data, many messages, external mail data if available and all 1,536 state-byte transitions. Verify byte identity separately from full-transition agreement. Compare the logical counter, the external comparator, the independent checker, the optional literal kernel replay and statically linked implementations. No execution of supplied code. Report time to first verified solution and additional integration effort separately.
