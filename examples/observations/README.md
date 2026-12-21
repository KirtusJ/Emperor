# What does a mean of 4 tell us?

We want the equally weighted mean of A minus B over occasions 1, 2 and 3.
Run the [comparison from the review](../../review/quantities.md) in this directory
with Python's standard library.

```sh
python paired.py intended.txt partial.csv
python paired.py intended.txt two.csv
python paired.py intended.txt complete.csv
python -B -m unittest -v test_paired
```

Each calculation prints the same first line, `observed_mean=4`.

| Input | Pairs used | Possible full mean | Can the full mean be 4? |
|---|---|---|---|
| partial.csv | 2 only | [−11/3, 3] | Impossible |
| two.csv | 1 and 2 | [2/3, 4] | Only if A at occasion 3 is 10 |
| complete.csv | 1, 2 and 3 | [4, 4] | Yes, each difference is 4 |

The last two datasets use B = 6 at occasion 3. The first uses B = 9.
Filling the two blanks in the first with B = 0 and A = 10 gives 3, its upper
endpoint. The tests check both endpoints and the case of no observed pairs.

`intended.txt` lists unique IDs, one digit string per line. Each ID needs one
CSV row, in any order. An empty cell represents an unknown reading anywhere
from 0 to 10. For a lower bound, set missing A to 0 and missing B to 10.
Reverse those choices for the upper bound. The script uses exact fractions
for decimal inputs and reports the full mean only when every pair is present.

Try `python paired.py intended.txt reduced.csv`. Both instruments have only
occasion 2. The script rejects the omitted rows with exit code 2. This check
depends on a separate, accurate roster. Reducing the roster too would change
the question.

## Arithmetic in Lean

Run `lean Bounds.lean` in this directory with Lean 4.19.0. No external
library is required. [Five theorems](Bounds.lean) use readings on an
integer grid scaled by any positive denominator. They give the full
range of possible numerators in the first example, its endpoints,
the exclusion of 4, the second example's condition for reaching 4
and the complete example's value. The constants were transcribed
by hand. The proof does not check that transcription, the Python
program or the source of the data.

## Optional library comparison

We also ran the indexed and positional calculations separately on Python 3.14.7
with NumPy 2.5.5, pandas 3.1.2 and xarray 2026.12.0. To repeat the comparison
in an environment with those packages, omit each instrument's missing readings
and keep the occasion numbers as keys.

```python
import numpy as np
import pandas as pd
import xarray as xr

def compare(a, b):
    print((np.array(list(a.values())) - np.array(list(b.values()))).mean())
    d = pd.Series(a) - pd.Series(b)
    print(d.mean(), d.mean(skipna=False))
    x, y = [xr.DataArray(list(v.values()), dims=["occasion"],
                         coords={"occasion": list(v)}) for v in (a, b)]
    print((x - y).mean().item())
    try:
        xr.align(x, y, join="exact")
    except ValueError as error:
        print(type(error).__name__)

compare({1: 4, 2: 7}, {2: 3, 3: 9})
compare({2: 7}, {2: 3})
```

For the first input NumPy returned −0.5. pandas and xarray both returned 4.
With `skipna=False` pandas returned NaN, and exact alignment raised
`AlignmentError`. For the reduced input all means were 4 and exact alignment
succeeded. Neither series contains evidence of the other two intended occasions.
