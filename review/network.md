# Source access in the first research exchange

Three participants could request public sources through separate PCP-OS guest environments. Each chose initial readings. The coordinator also supplied follow-up references, selected search terms and checked claims against the primary texts separately. The [reading log](readings.tsv) records the first set of successful transfers, including a misleading success.

| Subject | Completed document requests | Discussion exchanges using the guest route |
|---|---:|---:|
| Scripting and Python | 17 | 7 |
| Runtime inspection | 16 | 7 |
| Provenance | 15 | 7 |
| Total | 48 | 21 |

The 48 entries contain 39 distinct address strings. They returned 141,802 bytes of excerpts and headers. Several requests referred to the same source. The number of requests is neither the number of independent confirmations nor a measure of how much anyone understood.

## What the guests did

1. A request with a public address and search terms was prepared for the participant. A dedicated PCP-OS guest booted under QEMU and transmitted that request over its virtual Ethernet device.
2. A restricted relay on the host checked the request and fetched the document over HTTPS. It extracted text and selected windows around search terms. With no match it could supply the opening passage.
3. The relay returned the selection to the guest. The local check compared the request and returned data to the host records, checked that traffic flowed both ways and confirmed the guest readback.
4. A separate guest exchange carried the follow-up question and excerpts to the participant's external service and returned its reply. The local comparison found each of the 48 selections in a subsequent question for the intended participant.

Each exchange used a fresh guest program. The 69 recorded program identifiers were distinct and shared one kernel identifier. Models ran externally. A guest could send and receive data over a private network using ARP, IPv4 and UDP. The host held credentials, connected to remote services and determined which requests it would relay. This establishes mediated access on the participating machine. It supplies no evidence of unrestricted browsing, persistent guest sessions, independent host calibration or independent model training.

## A successful transfer with the wrong content

The [former pandas guide](https://pandas.pydata.org/docs/user_guide/copy_on_write.html) returned HTTP 200 with a 230-byte body. Its 36 characters of normalized text announced a move. All the local transport checks passed. The coordinator followed the reference to the [migration guide](https://pandas.pydata.org/docs/user_guide/migration.html) and supplied a separate reading on the [warning category](https://pandas.pydata.org/docs/reference/api/pandas.errors.ChainedAssignmentError.html). The status and byte counts alone would have exaggerated the evidence for the original claim.

## How to interpret the log

Each row gives the host time in UTC, research topic, final URL, HTTP status, body length in bytes, normalized character count, size of the returned selection including its header, and SHA-256 digests of the body and returned bytes. Group by subject to recover the request counts and sum the returned byte column to recover the volume. The rows cover completed document requests in this checkpoint only.

The topic identifies the recipient. Some first-round headers credited a recipient with selecting a source even when it had been suggested to them. We do not infer authorship from that label. The log omits prompts, text extracts, credentials and private machine details. It permits aggregate checks. It cannot independently reproduce the private exchange or guarantee a live web page still serves the same body.

## Later exceptions

Through the close of initial grounding, the private register contained 96 successful guest document reads including the 48 above. The local comparison located 93 selections in follow-up questions. A local filter stopped a proposed request containing public workflow material. We kept the filter intact and withheld three selections, then sent a smaller question with the relevant job times. The recipient knew which facts came from the coordinator. One request to the publisher of the units survey returned HTTP 403. The coordinator read the article separately and identified the summary as secondary evidence to the participant. Neither event is counted as a successful end-to-end reading of the excluded passages.
