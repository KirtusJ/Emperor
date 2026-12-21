# Emperor

Emperor investigates how people and AI hand off ordinary files for review. The first experiment compares a small inventory checker with existing tools and direct reporting by the application.

## An example from everyday work

Three programs exit with status 1. A copy finished successfully, a comparison found differences, and a test failed. A script that treats every nonzero status as a failed operation will mishandle at least one of them. All three conventions are documented.

[Robocopy return codes](https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/robocopy) · [Git diff with `--exit-code`](https://git-scm.com/docs/git-diff) · [pytest exit codes](https://docs.pytest.org/en/stable/reference/exit-codes.html)

A competent caller can handle this with a few ordinary lines of Python. That makes it a useful starting question. When does a team need more than the tools it already has?

## Research record

- [Working needs and disagreements](review/design.md) distinguishes personal preferences from requirements and observations.
- [What existing software provides](review/grounding.md) compares concrete interfaces and their limits.
- [Three decisions in scripting work](review/decisions.md) follows the evidence from a regression, a Python proposal and the registry entry for a published image.
- [An interrupted scientific calculation](review/handoff.md) examines what a successor can tell from the same evidence.
- [Evidence from people and software agents](review/studies.md) examines how practitioners find past work and what agents do with guidance.
- [Source access](review/network.md) explains what the guest environments could verify.
- [Method and scope](review/README.md) describes the review and the conditions for advancing a proposal.
- [Research checkpoints](review/baselines.md) records the status of the investigation.

Initial grounding is complete. The [construction plan](review/experiment.md) gives the comparison and rejection criteria for the alpha.

Kirtus Justus · [MIT license](LICENSE) · [AI acknowledgements](ACKNOWLEDGEMENTS.md)
