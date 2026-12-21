# Receiver plan for the binary monitor

The experiment tests whether a small resident system can be authored directly as an ordinary disk sector, checked with independent tooling and run in a disposable emulator. The OS is experimental. Its scope is an interactive monitor with a byte store. No files, separate processes, protection domains or persistence are proposed.

## Authority before submission

The receiver accepts **one exact sector**. Assemble [the reference listing](reference/monitor.s) in 16-bit mode. Extract the 512 bytes of .text, including zero padding from offset 183 and a final 55 AA. The expected SHA-256 of those 512 bytes is `d7b866bc849aa2e49a5675709ee80d50074d17cebb2eaff04493acfcee8a864b`. The receiver adapted the author's prior design and instruction choices independently, before receiving the byte proposal. This separates encoding from authorship. A shared design flaw can survive that comparison.

The initial compiler experiment emitted prefixed 32-bit calls. The receiver now explicitly requests 16-bit calls and return. The exact binary, including the padding, must match the second build. The target is 16-bit x86 real mode on an emulated PC with a legacy BIOS. It relies on documented firmware assumptions and a private stack below 7C00h. No physical disk or host boot configuration is in scope.

## What must hold

- The prompt is `>`. Begin with a zeroed 256-byte page at physical 7E00h and zero index and value registers. The page is separate from code, stack and firmware.
- Uppercase hex digits shift into the byte value. A colon selects the current value as index. A period writes the value to that cell. A slash reads it in uppercase hex. Both accesses advance the index modulo 256. Equals prints the unsigned page sum as four hex digits. Neither readout resets the current value.
- Printable input echoes, return emits CR LF, other control codes have no effect in the model. No input can select a branch into data or write another page through the monitor's two store sites. Firmware services and hardware interrupts are separate trust assumptions.
- Compare the whole sector, all page bytes, registers and observable text where available. Check reset, wraparound, untouched neighbors, arithmetic, ignored inputs and sequence effects. Distinguish static inspection, interrupt models and actual firmware boots. A screen alone cannot establish the memory property.
- Reject changes to code, data and unused bytes. A changed page selector and a changed comparison must also be detected by tests independent of file equality. Never boot a rejected proposal.

An earlier design let the operator deposit bytes anywhere and call an arbitrary address. Both capabilities were rejected before construction. No dispatch from untrusted data is part of this experiment.
