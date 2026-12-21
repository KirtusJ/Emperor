# Inventory experiment

**Decision.** Keep the implementation in this experiment. Ordinary sorted checksum regeneration detected the same changes. Neither solution determines which binary an AI should write or whether it made the right edit. There is no case here for maintaining an additional inventory program in the working alpha.

## What we compared

- [compare.py](compare.py) generates its own regular files under a temporary directory. Run `python -IBS review/controls/compare.py` with Python 3.11 or newer and GNU Bash, coreutils, findutils and diffutils. The Windows measurement used Git for Windows Bash 5.3.15 and coreutils 8.32. [Raw results](timings.txt).
- [bag_control.py](bag_control.py) is independent of the first experiment. In a separate environment with bagit 1.9.0, run `python -IB review/controls/bag_control.py` without optimization. [Raw results](bags.jsonl).
- [emperor.py](../../emperor.py) inventories a small, stationary, trusted local directory. Run `python -B -m unittest discover -s tests`. It accepts a restricted ASCII path set and rejects links. It does not provide a snapshot, restrict active writers or include file permissions and empty directories. A failed sync may leave an unusable receipt. A receipt carries no authority by itself.

Use an independent expectation. Checking an accompanying list only against the files next to it can succeed on a different delivery.

| Fixture | Listed entries | Full list | Python check |
|---|---|---|---|
| Original | match | match | match |
| Extra file | match | different | different |
| Removed file | different | different | different |
| Changed input, unchanged output | different | different | different |
| Replaced files and their local list | different | different | different |
| Renamed file | different | different | different |
| Reversed creation order | match | match | match |

All columns here use retained external evidence. In the replacement case, both GNU procedures passed with the replacement's own list. Keeping the old expected ID while supplying the replacement list caused the Python check to return `receipt_mismatch` before inspecting the file contents. This result alone says nothing about the directory. In the raw log, the four digits are exit codes for listed and full checks against external then accompanying evidence.

We reproduced the same standard binary-mode checksum lines in all seven cases. A separate test runs a program, edits the program without updating the output, then inventories them together. The inventory matches while a rerun contradicts the output. Related [tests](../../tests/test_inventory.py) vary external notes, line endings, links, malformed requests and case collisions. The [three-platform run](https://github.com/KirtusJ/Emperor/actions/runs/50744878219) covered inventory and observation unit tests. Individual cases have platform-specific skips.

Full BagIt validation in this implementation detected added and removed payload files and changes to a listed tag. A new valid bag with a different input passed. So did a new valid bag whose review text changed, but whose payload stayed the same. Independent expectations on the corresponding manifests distinguish these cases. See [RFC 8493](https://www.rfc-editor.org/rfc/rfc8493.html). The version 1.0 fixture was hand-built. We did not evaluate every permitted bag or every implementation.

## Cost on one host

Median elapsed milliseconds for nine timed checks after one warm-up per method, rotating method order. Windows, Intel Core i5-10210U, Python 3.14.7. The machine also handled other work.

| Fixture | Bash pipeline | Python process | Python already running |
|---|---:|---:|---:|
| 2 × 128 B | 225 | 191 | 2.5 |
| 512 × 128 B | 565 | 550 | 188 |
| 1 × 16 MiB | 493 | 424 | 104 |

The pipeline includes shell and utility startup. The Python process includes interpreter startup. The last column avoids both. The programs perform different supporting checks. Timings varied substantially within each series. No cross-platform ranking or benefit to a developer follows. We did not time writing, verifying or maintaining a special-purpose script for each caller.

An initial implementation incorrectly rejected stable FAT32 files because Windows reported different change-time values through the path and the open descriptor. We compared explicit creation time where available on Windows and reran the same vector on NTFS and FAT32. See [Python file timestamps](https://docs.python.org/3/library/os.html#os.stat_result.st_ctime_ns) and [Windows file times](https://learn.microsoft.com/en-us/windows/win32/sysinfo/file-times). This fix does not turn metadata sampling into a guarantee against concurrent modification.
