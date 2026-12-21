# Evidence from people and software agents

The research question is whether a change in the way collaborators work improves a decision. Following an instruction, resolving an issue, repeating an experiment and saving a person's time are four different outcomes.

## What human studies can tell us

**Finding earlier work.** [Epperson and colleagues, §6.3](https://willepperson.com/papers/reuse-sharing-DS-icse22.pdf#page=6) interviewed 17 data scientists at Microsoft and surveyed 132 more. Asked how they found prior code, respondents most often cited asking a teammate (70% of responses), followed by team documentation (13%) and keyword search (10%). A colleague who remembers the work is a serious alternative to any proposed tool. These numbers describe how people searched. They do not measure success or recovery after someone leaves.

**Taking over a script.** [Reproducibility debt, §5.4.2](https://link.springer.com/article/10.1007/s10664-026-10973-6) reports 23 interviews and a survey with 59 participants. The researchers heard about developers having to reconstruct how scientists' scripts worked and supply missing documentation. Python was common and project sizes varied widely. These experiences identify a real cost to a successor in one setting, without assigning a general price to it.

**Interpreting another person's work.** [Wang and colleagues](https://lilicoding.github.io/papers/wang2020assessing.pdf) studied a sample of 936 published notebooks considered executable in principle. In that sample the straightforward approaches they considered failed to reproduce 73%. That warrants taking execution order and missing context seriously. It does not show that 73% of notebook results are wrong, or that recording every action would reproduce them.

**Responding to advice.** In [interviews with 20 developers](https://research.google/pubs/why-dont-software-developers-use-static-analysis-tools-to-find-bugs/), false alarms and presentation were among the barriers to using static analysis. This is a reason to count distracting interruptions. It gives no general rate of alarm fatigue.

**Choosing between exploration and execution.** [Barke, James and Polikarpova](https://arxiv.org/abs/2206.15000) describe programmers using code suggestions both to accelerate familiar work and to explore unfamiliar problems. Their study included tasks chosen to examine the distinction. An interface could help in one setting and get in the way in the other.

## What agent studies can tell us

**Changing the interface.** In [SWE-agent, Table 1](https://arxiv.org/pdf/2405.15793), the reported resolution rates on SWE-bench Lite with the same underlying model were 11% for the shell-only system and 18% for the full system. This comparison changes multiple conditions. It gives a reason to study interfaces. It cannot assign the difference to any single feature, much less establish a preferred storage format.

**Supplying more information.** [Gloaguen and colleagues](https://arxiv.org/abs/2602.11988) evaluated context files on Python tasks. They report no general improvement in task success and more than 20% higher average inference costs. [Voria and colleagues](https://arxiv.org/abs/2611.13709) studied observable adherence to instructions in linked changes. A change can satisfy a specific rule while missing the user's aim. An observational match between instructions and a commit also leaves open how the author would have acted without the instructions.

Neither result establishes whether a short, relevant explanation at the point of a particular edit would be useful. We have no direct comparison for that question.

## Limits on any future comparison

[METR's account of revising a developer experiment](https://metr.org/blog/2026-02-24-uplift-update/) identifies selection of participants and tasks, payment and the challenge of measuring time spent on concurrent work. Before interpreting a difference, ask who chose the cases, which attempts were omitted and who absorbed the extra work.

A useful comparison here would include an experienced maintainer using ordinary tools, a case in which doing nothing is appropriate and a case with insufficient evidence to act. The outcome of interest is the quality of the decision given the available evidence. Record review effort, false alarms and incomplete work separately. These are considerations for a future study. We have conducted no human study or performance trial.
