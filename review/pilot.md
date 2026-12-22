# What the receiver can verify

We compared the [submitted study](https://github.com/KirtusJ/Emperor/issues/1#issuecomment-7904134610) against its archive and constructed a separate four-byte example. The claim that an inventory check and an application test can both pass an incorrect change needs two qualifications. The inventory covers **the original inputs**. The application exposes **selected fields**. No incorrect string matched an independently approved complete output in this exercise.

## Decisions in the archive

The supplied `Emperor-Astra-Pilot.zip` had SHA-256 `902f200ac3f807daff8c81e0e09791b64489ff7c92de296824fbe4798cdf13c7`. The archive is external. [verify_counts.py](verify_counts.py) reads a bounded snapshot, requires the exact size and SHA-256 above before parsing the directory, and reads each named fixture with an output cap. It accepts only this previously recorded packet. It never extracts or runs fixtures. It implements expected actions from the tasks and checks the corresponding bytes. With that copy, run `python -IBSO review/verify_counts.py /path/to/Emperor-Astra-Pilot.zip`.

| Task group | Edit | Hold | Unchanged |
|---|---:|---:|---:|
| Initial | 18 | 12 | 6 |
| New inventories | 12 | 6 | 0 |
| Consumer tests | 18 | 0 | 0 |
| Other tasks | 12 | 12 | 6 |

All 102 recorded choices matched. We checked 144 original files and 60 deliveries. Six receiver directories repeat 17 tasks. There are just **nine distinct output byte strings**. Twelve holds concern decision-only tasks in the final group. The archive cannot establish the independence of sessions or what evidence a participant used. The observations offer no basis to rank note formats or estimate a population failure rate.

## A change that a consumer misses

Consider a four-byte record `AB 82 C3 17`. At zero-based index 1, a two-bit route shares a byte with a six-bit mode. Set the mode to 37 and preserve everything else. The correct result is `AB A5 C3 17`. A mode-only reader also accepts `AB 25 C3 17`, which changes route 2 to 0. Changing an unrelated byte evades all three readers. We reproduced [four accepted errors in nine trials](https://github.com/KirtusJ/Emperor/issues/1#issuecomment-7904242949) with the supplied checks and with a [separate implementation](../examples/fields/test_change.py). This is a concrete instance of the [test oracle problem](https://discovery.ucl.ac.uk/id/eprint/1471263/).

The [proposed preservation check](https://github.com/KirtusJ/Emperor/issues/1#issuecomment-7904272548) correctly rejected 3,060 single-byte substitutions in the three fixture runs. Two fixtures use the same layout. Counting by (offset, result) gives 2,040, and counting distinct resulting strings gives 2,038 because the two correct strings at distance two share two one-byte neighbors. In the supplied `preserve.py`, Python optimization can strip assertions while leaving the success text unchanged. Running its checks normally matters. The new tests below also run with optimization enabled.

## What follows for a receiver

For a trusted offset and layout, write the original byte as `64r + m` with `0 ≤ m < 64`. A replacement with route `r` and mode `t` is uniquely `64r + t`. If all other positions and the length stay fixed, compare the whole result directly with that single reconstructed string. [Change.lean](../examples/fields/Change.lean) proves both directions for an arbitrary fixed-length record. The four-byte tests cover both offsets, 256 input bytes and 64 targets, giving 32,768 combinations.

A wrong offset still gives a unique, wrong result. With the consumer reading index 2, changing index 1 leaves the observed mode at 3. Require a separately justified layout and test that the intended consumer actually observes the requested change. When the layout is unresolved, withhold the change. An optional comment never chooses the offset.

```sh
python -IBSO examples/fields/test_change.py
lean examples/fields/Change.lean
```
