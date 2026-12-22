# Verification coverage and remaining assumptions

A proof about a byte loop, a decision to use it, and a measurement of
the resulting application answer different questions. Start from the
claim you need. The following controls address a review of
[Emperor 473ffee](https://github.com/KirtusJ/Emperor/tree/473ffee04430c64282e1ab010e7dc5d08f30a5de)
and [Splendida 3a8ac9d](https://github.com/KirtusJ/Splendida/tree/3a8ac9daa874eeea330b6314bc44caceccec1fe3).
The [workflow](../.github/workflows/fold.yml) pins the corresponding
receiver for replay. A stronger check does not establish that a failure
occurred in an earlier deployment.

## Which instructions will run?

- The [static bindings](../languages/x86-64/fold/LeafBindings.md) check
  callable address, readable alias and extent. Fixed fixtures must match
  the linked slice. The ELF labels are hidden. Address equality assumes
  stable executable mappings. Indirect branch tracking and Windows
  Control Flow Guard compatibility remain deployment questions.
- The [desktop predicate binding](../bindings/rust/README.md) verifies
  an owned buffer through an in-process library. It does not launch a
  checker or the proposed code. The host still chooses the goal and
  trusts the linked library.
- [Generator output](../languages/x86-64/fold/synthesis/README.md) needs
  its own receiver decision. The [seeded comparison](../languages/x86-64/fold/cross/Random.md)
  separates generation, checking and optional emulation. Timing runs
  use reviewed fixtures. See [raw measurements and losses](../languages/x86-64/fold/synthesis/Measurements.md).
- The [monitor decoder](../os/decode.py) constrains instruction prefixes.
  [Return checks](../os/invariant/Monitor.lean), frame controls and
  [bounded observations](../os/TRACE.md) have separate scopes.
  The [boot harness](../os/boot_test.py) stages the disk it checks.
  The [artwork entry guard](../design/relief/src/entry_guard.rs)
  protects entry to that utility, outside the monitor claim.

## Which mathematical facts transfer?

- [Register widths](https://github.com/KirtusJ/Splendida/blob/3308da36d0a61936a42b1e9d6bcde926e40e100f/docs/register-width.md)
  and [packed lanes](https://github.com/KirtusJ/Splendida/blob/3308da36d0a61936a42b1e9d6bcde926e40e100f/docs/packed-width.md)
  connect byte operations to modeled widened values. They do not derive
  instruction semantics from a hardware specification.
- [Fenced loop replay](https://github.com/KirtusJ/Splendida/blob/3308da36d0a61936a42b1e9d6bcde926e40e100f/docs/fenced-replay.md)
  checks placement. It gives no cache or speculation guarantee.
  [Scatter image checking](https://github.com/KirtusJ/Splendida/blob/3308da36d0a61936a42b1e9d6bcde926e40e100f/docs/scatter-image.md)
  binds the layout and branch targets. The [separate instruction model](../languages/x86-64/fold/scatter/oracle/README.md)
  exercises concrete calls with nonzero preserved registers.
- The [application proof inventory](../tests/lean.py) checks warnings and
  [axiom dependencies](../tests/Axioms.lean). The approved dependencies
  are `propext`, `Classical.choice` and `Quot.sound`. The inventory
  excludes unsafe roots and the separately built x86 instruction model.
  It does not prove equivalence of Rust and Lean.

## Limits and error reporting

[Verification of the published study](verify_counts.py) accepts only
the pinned archive before decoding. This addresses a fixed input. We
did not establish the alleged general ZIP failure. File readers preflight
regular inputs where required. Concurrent path replacement, I/O latency
and platform-specific blocking are still host concerns. Readers handle
interrupted calls separately from end of input.

The companion receiver checks representable output capacity, streaming
lookahead before position overflow and [order evidence](https://github.com/KirtusJ/Splendida/blob/3308da36d0a61936a42b1e9d6bcde926e40e100f/docs/order.md)
including malformed and over-budget cases. Ambiguous standard input is
refused. Application-specific checks such as [member mask counters](../languages/x86-64/fold/applications/members/masks.rs)
remain distinct from language guarantees.

[Routing tests](../languages/x86-64/fold/circuit/README.md) validate a
proposed graph against independently chosen connections. They cannot
establish that a receiver selected the intended graph or that a scheduler
supplies service. See the [conditional service argument](https://github.com/KirtusJ/Splendida/blob/3308da36d0a61936a42b1e9d6bcde926e40e100f/docs/grant.md)
for the consequences of intermittent requests.
