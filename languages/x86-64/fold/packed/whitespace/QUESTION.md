# Byte policy and Git review

The independent task received after the [freeze](https://github.com/KirtusJ/Emperor/tree/b732fa286a0dbcc2fd234a9d84d63a27c5e4fbe2/languages/x86-64/fold/packed) asks for two byte events.

1. Count each tab immediately preceded by a space in initial indentation. Only space and tab extend indentation.
2. Count LF if preceded on that line by a space, tab or carriage return.

Accept arbitrary bytes. The total is required on **every prefix**. CR ends indentation without resetting the line. There is no end-of-file operation. No test of blank lines at EOF or trailing blanks on an unterminated final line is requested.

The proposal also predicts agreement with two Git whitespace diagnostics. Test the literal rule first. Distinguish occurrence counts, diagnostic flags and decisions to reject. Do not change an event definition to turn a failed comparison into a match.
