# First-fault synthesis

The [interlock](interlock.py) tracks two switches. Byte 0 leaves the
switches alone. Bytes 1 and 2 turn on one switch. Turning it on twice
is a fault. Byte 3 clears a nonempty pair. An empty clear or any other
byte is a fault. Fault state 4 absorbs all bytes. Only its first entry
emits an event.

## Three separate experiments

1. The table was fixed before trying the submitted stochastic search.
   Seeds 1, 17 and 73 with 2,500,000 steps, eight first-stage attempts
   and two tries each returned no proposal in approximately 28, 26 and
   26 seconds. This is a bounded negative result.
2. A deterministic constructor used the shape of this task. Its
   [108-byte body](programs/interlock) uses representatives
   0, 3, 2, 1 and 255. After freezing the
   [implementation](https://github.com/KirtusJ/Emperor/commit/d2ab4f51fcd12aeb0a43112b00ac024a43d3ffc9),
   two further transition matrices were supplied independently of that
   implementation. The constructor returned a 101-byte body for the
   first and **no proposal for the second**.
3. The subsequent fallback covers the second task with a 179-byte body.
   This is a response to an observed failure. The original result stays
   one success in two. The [two matrices and replay](columns.py) fix
   the original FT01 digests. Both new programs passed the two Rust
   receivers and exact kernel receipt replay for both calling conventions.

## Why the fallback works

The fast construction searches a restricted factorization into an input
tag, a validity window and a dictionary indexed by three bits. Tags can
collide on cells requiring different successors. Failing to find a
factorization says nothing about the existence of another ER01 program.

The fallback in [factor.rs](factor.rs) has a precise domain. There are
four live states 0–3 and four active input columns 0–3. Each cell chooses
any destination in 0–4. All other input bytes enter state 4, which is
absorbing. An event is mandatory on entry to 4 from any other state
and forbidden elsewhere. These conditions refer to all five rows.

Encode 4 by 255. Put a live bit at position 8x+q for each active live
transition. Compute the miss on the original state and byte. In each
selected row bit 7 is clear, hence the old sink always misses. The
window also misses for x ≥ 4. Negating the miss bit gives a byte mask
of 0 or 255. With Y equal to the encoded state OR 4(x mod 4), a live
tag never exceeds 15. Unsigned Y < mask emits exactly on first entry.
The tag uses only the low two input bits **even outside** the window.

The second word contains eight nibbles. Nibble q+4i stores the two
successors at columns i and i+2, with the bit positions of the second
successor swapped. A fault destination occupies a zero placeholder.
Use the tag to select a pair, mask out the unwanted half and decode via
a second fixed replacement. OR in the miss mask last. An invalid input
can have the same tag as a valid input, but the mask distinguishes them.

[The parametric Lean argument](https://github.com/KirtusJ/Splendida/blob/main/docs/four-columns.md)
covers the layout and modeled rules for 5¹⁶ possible labelled matrices.
It does not enumerate them or prove the Rust generator. The Rust test
varies each of the eight positions through 25 destination pairs, then
rechecks all 1,280 transitions on each instance under both ABIs.
A separately checked literal example connects one byte encoding to
the rule sequence. Keep checking every emitted artifact.

## Reading less data

[First-fault evidence](https://github.com/KirtusJ/Splendida/blob/main/docs/first-fault.md)
checks that the change in the fault indicator equals the event for every
state and byte. The observation is the final state and count only. Once
a chunk returns in the fault state, later bytes cannot change either.
Skipping the tail requires an independent record boundary. A transport
may still need to drain, validate or authenticate the remaining bytes.
Early stopping exposes information through time and which pages are read.
The [timings](Measurements.md) compare equally chunked Rust and C controls.
