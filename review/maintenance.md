# Evidence at the point of change

Documentation can be accurate while a maintainer still makes a mistake. We distinguish three questions. Does the relevant fact exist? Can a maintainer find it before acting? Does it settle the particular decision?

## What an upgrade changes

| Case | Documented behavior | What it does not settle |
|---|---|---|
| NumPy scalar promotion | The [2.0 migration guide](https://numpy.org/doc/stable/numpy_2_0_migration_guide.html) shows a binary32 scalar plus a Python float producing binary32 where binary64 had been returned. | The example uses exactly representable numbers. A dtype change alone establishes neither a numerical error nor a tolerance violation. |
| pandas chained assignment | [2.2 release notes](https://pandas.pydata.org/docs/whatsnew/v2.2.0.html#chained-assignment) document the transition. The [migration guide](https://pandas.pydata.org/docs/user_guide/migration.html) explains why updating a temporary result cannot update the parent under copy-on-write. | A [ChainedAssignmentError](https://pandas.pydata.org/docs/reference/api/pandas.errors.ChainedAssignmentError.html) is documented as a warning. What a particular process displays or promotes to an exception depends on [warning policy](https://docs.python.org/3/library/warnings.html). |
| R data frames | The [R manual](https://stat.ethz.ch/R-manual/R-devel/library/base/html/data.frame.html) dates the change of the default for `stringsAsFactors` to R 4.0.0. | A caller might specify the setting explicitly. A task might care about factor levels, their order, or neither. |

The [Ruff NPY201 rule](https://docs.astral.sh/ruff/rules/numpy2-deprecation/) addresses removed names. Its documented scope gives no assurance that a script is insensitive to numeric promotion. Likewise, [PEP 702](https://peps.python.org/pep-0702/) gives tools a deprecation mechanism. It supplies no general account of every semantic change in still-supported operations.

Each case was selected because a participant remembered or found an example. These are poor data for estimating how often migration notes are absent. They support a narrower claim. A release note, a warning observed at runtime, a diagnostic emitted by a static tool and the application's required behavior are distinct evidence.

## What counts as a tie?

In the [completion-order example](design.md#a-maintainer-makes-sorting-reproducible), first define the comparator and the order at its input. Then ask what stability promises.

- [Python](https://docs.python.org/3/howto/sorting.html#sort-stability-and-complex-sorts) preserves the relative input order of equal keys. [ECMAScript](https://tc39.es/ecma262/multipage/indexed-collections.html#sec-sortindexedproperties) specifies stability subject to its ordering conditions.
- [Ruby 3.4](https://docs.ruby-lang.org/en/3.4/Array.html#method-i-sort) leaves the relative order of ties indeterminate. This permits reordering. It does not predict reordering on any particular input.
- [NumPy](https://numpy.org/doc/stable/reference/generated/numpy.sort.html) can use unspecified fields of a structured dtype as tie-breakers. Selecting a stable algorithm need not make records with the same priority compare equal.

A port can reproduce the visible answer on an ordered fixture and still violate the intended property. Include reversed arrival order when assessing a change. If the specification never identifies a meaningful order, software should leave that question open for the responsible party.

## Where to put a constraint

[Architecture decision records](https://cognitect.com/blog/2011/11/15/documenting-architecture-decisions) already give maintainers a place for context, status and consequences. [PEP 1](https://peps.python.org/pep-0001/) asks authors to explain alternatives and objections. These are precedents for a practice. They do not measure its effectiveness.

[Ruff TID251](https://docs.astral.sh/ruff/rules/banned-api/) can flag a disallowed import. [ESLint](https://eslint.org/docs/latest/rules/no-restricted-syntax) can attach messages to selected syntax patterns. [Path-specific guidance](https://docs.github.com/en/copilot/concepts/prompting-and-context/custom-instructions) can bring relevant context to some AI interactions, with support varying by client and task.

Those approaches act on different things. A restriction on syntax can be precise and still be the wrong restriction for the behavior at issue. An explanation can describe the right behavior and never reach the maintainer. A useful comparison would include the cost of irrelevant warnings and an edit that preserves the behavior by a different mechanism.
