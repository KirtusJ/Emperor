# Owned replacement, size and overlap

Can a service change its behavior after receiving data, release old policy storage, and justify generating machine code instead of checking a new data table? Use the [same host](../src/exchange.rs), [history checker](https://github.com/KirtusJ/Splendida/blob/4315a21b48f1e14547f472099ec14e725eb6f2c4/src/fold/stream/history.rs), oracle and inputs on both paths. This follow-up does not revisit assistant success rates. It isolates local work inside one process.

## Decisions before timing

Use the release build of [live-overlap](overlap.rs), no CPU affinity or priority changes, on the same interactive x86-64 Windows machine. Use fresh processes for `sizes` and `mix`, in that order. Both begin with a short functional check. No simultaneous compiler, model call or other intentional load. Retain positive and negative results. Any incorrect result, unexpected refusal or failed reclamation invalidates that run. Do not discard tails.

Measure elapsed nanoseconds with Rust's monotonic clock. The comparisons alternate native-first and data-first in equal proportions. A fixed shuffle interleaves sizes, order, and distributions. Each pair receives the same already allocated, oracle-read slice. This favors cache reuse by the second path. Report order effects. Timing at the resolution of a few clock ticks cannot support claims about small differences.

Both arms receive the same policy independently of the candidate. Build either a 512-cell dense Rust table or a short checked ER01 pair scanner. Each uses the same version store and checks every input against the policy before accepting it. The native host additionally checks code, permissions and representation. All programs count overlapping pairs.

## Suffix size

The initial resident rule counts `aa`. After consuming one `a`, install the rule for `ab` and carry the pending state through adoption. The primary interval begins before proposal construction and ends after a successful checked suffix call. Split out preparation and publication, adoption, and the call. Record the separate final oracle comparison, drop and shutdown time. Establishing the incumbent, creating the stimulus, computing the reference in advance and CSV output are outside the interval.

Use 16 pairs per distribution and suffix length. Lengths in bytes are 0, 64, 1024, 4096, 65536, 262144, 1048576 and 16777216. One stream draws approximately uniform symbols from four letters. The other starts at `a` and resamples with probability 1/16 per byte, using separate bits for the symbol. Neither represents an application trace.

Report the median of paired ratios (native divided by data) and wins. Count a practical advantage at a size only if at least 14 of 16 results favor that arm by more than 5% and both order groups' medians favor it by more than 5%. A measured crossover needs qualifying advantages for opposite arms at different sizes in the same distribution. These are descriptive screening rules within a single run. They imply neither independent samples nor a universal break-even size.

## Overlapping lifetimes

Three readers subscribe at different generations. They pin rules `aa`, `ab` and `ba` respectively. Each sees the same prefix `aaaab` before a release signal. Between the second and third installations a wrong program must fail admission. A fourth publication attempt must stop at the three-version limit. The earlier readers must refuse an incompatible change, keep their old progress, and complete the input according to their own generations. The last reader follows its current generation. Compare every endpoint and count with a separate full-input sliding-window calculation. Release all three, check one current version remains, publish once more and close.

For each distribution use 64 pairs and 65,536 suffix bytes per reader. Measure the sum of the two middle updates, wall time from sending the first start signal to receipt of all three results, the individual reader intervals, and the separate release round trip. Report median, nearest-rank p95 and maximum. Thread creation, pinning, prefix scans, the two refusal checks by the publisher and oracle construction are outside the timed batch. Channel ordering guarantees overlapping pins, with no assumption of simultaneous execution. Use a three-version limit and an illustrative 16 ms batch budget. Count every miss. These limits describe this experiment only. The program checks charges and page counts, without measuring whole-process memory, enforcing real-time scheduling or modeling service arrivals.

Prefer the data path when both qualify. A native-only win on the batch screen would merit replication on a service trace with a real deadline and independent memory accounting.

## Replay

From this crate with the pinned sibling checkout, run on a trusted x86-64 host that permits these reviewed local tests. Do not weaken platform protections. Choose new output paths.

```sh
cargo build --release --offline --locked --bin live-overlap
target/release/live-overlap check
target/release/live-overlap sizes > sizes.csv
target/release/live-overlap mix > mix.csv
```
