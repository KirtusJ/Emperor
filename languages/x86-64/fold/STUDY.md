# Cost of adding one independently selected streaming task

Can a useful computation on an arbitrarily long sequence, up to the ABI limit, use a fixed set of register typing rules and one reusable proof of composition? The existing threshold receiver has a finite list of literal shapes. The boot monitor uses a different state semantics. Both provide limited evidence for the cost of new work. Charge the new machinery to the initial investment.

**Target scope.** A read-only slice transducer has one byte of state, starts in a specified encoding and emits a bit per byte. It returns the number of events and the final encoded state. This excludes general parsing, output buffers, secret-dependent timing guarantees, wide arithmetic and arbitrary control flow. Neither the target nor the test stands for x86 as a whole.

## Before selection

1. Implement and record exact versions of the Emperor checker, Splendida checker, proof assistance and formal rules. Commit the specification, tests, first applications, compiler settings and the rule for choosing the task. Name both immutable revisions before requesting the new task.
2. Use counting adjacent CR LF pairs, with an explicit carry across chunk boundaries, for development. Require at least two distinct correct native bodies, two calling conventions, one well-typed wrong body, and independent replay against the receiver's meaning. Record false refusals too.
3. The selector must have no implementation or application authorship. Supply the domain, limitations and list of existing applications but no candidate solutions. Request **one** useful, precisely specified different task. It must need input history, distinguish at least three reachable states, have a concrete source for its requirements and permit a reference implementation independent of the native bytes. If the task is ill-defined or outside the domain, publish that outcome. No redraw and no retuning the original result.
4. Record the requirement before implementing it. State any disambiguation and whether the result depends on it.

## Outcomes

* **Structural reuse** requires zero changes to either decoder, semantics, instruction set, typing rules, limits, ABI checks, proof search, checker, induction or proof format. Count additions to trusted assumptions and custom adapters with those changes. New program bytes, an application contract, an instance proof, reference implementation and tests are charged separately. A new application theorem about the meaning of a receiver table is work even if the machine checker stays unchanged.
* **Behavioral success** requires typed programs for both conventions, checked evidence for the receiver's independently written contract, finite comparison of every state and byte with an independent reference, and examples crossing a chunk boundary. Require a semantic negative control that still type-checks. State separately what the proof covers, which executions were only modeled, which ran as fixed local fixtures, and what remains assumed.
* **Cost** records a conservative UTC start and finish for infrastructure, then selection, implementation and reproduction. Include dead ends, waiting and other work that overlaps the window. Report elapsed wall hours, tool runs, source lines, file sizes, rejected attempts and changes to trusted code separately. Parallel wall time is counted once. No inference of human engineering hours, labor savings, general model ability or statistical significance from a single assisted trial.
* **Comparison** uses a plain reference implementation on the same task. Measure actual proof and type checking separately from invocation, startup and steady execution. Disclose the machine, workload, optimizer and uncertainty. Include adverse outcomes. A smaller file or an accepted certificate alone does not show practical advantage.

A refusal within the proposed domain is a result. A later extension can be tested separately, keeping the frozen decision intact.

## Context

[Proof-carrying code](https://static.usenix.org/publications/library/proceedings/osdi96/full_papers/necula/html/node2.html) places the policy with the consumer. [Typed assembly language](https://dash.harvard.edu/entities/publication/73120378-7eea-6bd4-e053-0100007fdf3b) supplies precedent for assembly-level types. [Vale](https://project-everest.github.io/vale/intro.html) and [Rattle's x86 model](https://github.com/anthropics/rattle/blob/main/x86-model/README.md) provide other ways to connect proofs with low-level programs. This study tests one restricted combination of direct binary input, a receiver-owned specification and a reusable proof rule. It makes no claim of priority.
