# Independent execution of the decoded images

The six checked-in [images](../examples) have one additional, optional execution path. [Capstone](https://www.capstone-engine.org/) decodes the bytes. [generate.py](generate.py) translates only the necessary operands and opcodes into the [x86lean](https://github.com/jyh/x86lean/tree/a27d5c2c185610c1b7aba965b9c9bb9c23b08512) model. Jumps use PC-relative displacements from the end of each instruction. [Driver.lean](Driver.lean) iterates the model's [instruction-pointer-based step](https://github.com/jyh/x86lean/blob/a27d5c2c185610c1b7aba965b9c9bb9c23b08512/X86/Program.lean). A straight fold over a list of decoded instructions would not revisit loop bodies.

Use a separate checkout at the linked commit with its own Lean toolchain (4.32.0-rc1 in the reference run) and Python with Capstone 5.0.9. From the directory containing this file, set `model` to that checkout and use a fresh destination.

```sh
set -eu
work=$(mktemp -d)
python3 -B ../witness.py
python3 -B generate.py "$work/Trial.lean"
(cd "$model" && lake build X86.Program && lake env lean -DwarningAsError=true --run "$work/Trial.lean")
```

Both calling conventions and three applications give 60 matches and six deliberately wrong ordered-list controls. The driver checks the return target, stack delta, preserved registers, count of visits to the store site, result word, destination with sentinels, input and frame fields.

Each trial checks RBX, RBP, RSI, RDI and R12–R15 against distinct nonzero initial values. SysV RDI starts at the frame address. Keeping RSI and RDI unchanged on SysV is a property of these images beyond the ABI requirement. A separate Lean `#guard` runs synthetic empty scans through the same trial for each calling convention. Clearing scratch R8 must pass, and individually clearing any of the eight checked registers must fail. These model-level controls run before the generated cases.

The translation layer, memory model and finite vectors are limitations. Code fetch, transient execution, faults from physical mappings and arbitrary variable bodies are outside this check. This is an optional differential test. The standard Emperor and Splendida build uses no x86lean dependency.
