# What existing software provides

**Initial external review · closed 21 December 2026 UTC.** The distinctions below come from documentation, published research and thought experiments. A documented feature can defeat the claim that no mechanism exists. Its presence does not tell us whether a particular team can find it, afford it or use it correctly.

## Scripts as an interface

[Ousterhout's case for scripting](https://www.tcl-lang.org/doc/scripting.html) describes the value of connecting components developed elsewhere. The essay is an argument from its period. Its categories are too broad to predict the cost, typing discipline or behavior of a modern program.

### Preparing a run

- [Python script metadata](https://packaging.python.org/en/latest/specifications/inline-script-metadata/) can describe dependencies, a Python version requirement and tool-specific settings. A dependency range leaves choices open. [uv can lock a script separately](https://docs.astral.sh/uv/guides/scripts/#locking-dependencies). These are different operations. Neither records the data a process later reads.
- [Python distribution metadata](https://docs.python.org/3/library/importlib.metadata.html) can help identify installed software. A distribution name need not correspond uniquely to an import. In R, [sessionInfo](https://stat.ethz.ch/R-manual/R-devel/library/utils/html/sessionInfo.html) reports information about a session including packages and platform. Identifying a version still leaves the question of what a program assumed about it.
- [PowerShell pipelines](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_pipelines) can pass objects between commands. The manual distinguishes native byte streams. [PowerShell encoding defaults](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_character_encoding) also vary across versions and operations. A model based on every script emitting lines of text already misses important cases.

### Inspecting a running calculation

[Jupyter messaging](https://jupyter-client.readthedocs.io/en/stable/messaging.html) supports inspection requests, replies that can carry multiple media types including JSON, parent messages and display updates. A kernel can emit asynchronous output after reporting idle. An idle status alone cannot close a record of every later effect.

The [Debug Adapter Protocol](https://microsoft.github.io/debug-adapter-protocol/overview) permits requests for scopes and variables. References tied to suspended execution expire on resumption. Some other references have different lifetime guidance. A useful live handle need not identify a persistent value.

An inspection can itself act. The [Python inspect documentation](https://docs.python.org/3/library/inspect.html#fetching-attributes-statically) explains how ordinary attribute lookup can run code. Static lookup avoids several such paths at the cost of missing some dynamically generated attributes. [CPython monitoring](https://peps.python.org/pep-0669/) allows tools to select events. It does not promise costless observation of arbitrary behavior.

### Distinguishing an observation from enforcement

[Python audit events](https://docs.python.org/3/library/audit_events.html) include calls involving imports, files and subprocesses. Some events include results. The [audit hook documentation](https://docs.python.org/3/library/sys.html#sys.addaudithook) explicitly rules out relying on Python hooks as a sandbox. [Deno](https://docs.deno.com/runtime/reference/permissions/) has explicit resource permissions and cautions about subprocesses and foreign libraries. [Node.js](https://nodejs.org/api/permissions.html) distinguishes accidental use by trusted code from hostile behavior.

[Linux network namespaces](https://man7.org/linux/man-pages/man7/network_namespaces.7.html) isolate particular networking resources. [Kernel documentation on system call filtering](https://docs.kernel.org/userspace-api/seccomp_filter.html) explains its limited role. One cannot deduce the absence of outside effects from the ability to discard a local snapshot. In particular, the research guests in this investigation intentionally reached a reference service.

The [Model Context Protocol tools specification](https://modelcontextprotocol.io/specification/2025-11-25/server/tools) already separates structured results, schema and annotations. Its [annotation rules](https://modelcontextprotocol.io/specification/2025-11-25/schema) caution against treating hints from an untrusted server as a basis for action. A description of an operation and enforcement of its permissions are separate claims.

## Reading the outcome

| Observation | What the named interface actually establishes |
|---|---|
| Process status 1 | [pytest](https://docs.pytest.org/en/stable/reference/exit-codes.html) reports test failures. [Git diff with `--exit-code`](https://git-scm.com/docs/git-diff) reports differences. [Robocopy](https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/robocopy) reports successful copying. The same integer permits different interpretations. |
| A Python timeout | [`subprocess.run` and `Popen.communicate`](https://docs.python.org/3/library/subprocess.html) have different cleanup behavior on timeout. Even terminating a process does not undo an effect already committed elsewhere. |
| No event in a log | [QueueHandler](https://docs.python.org/3/library/logging.handlers.html#logging.handlers.QueueHandler) can drop a record under specified error conditions. [OpenTelemetry's guidance](https://opentelemetry.io/docs/security/handling-sensitive-data/) also gives good reasons to limit collection deliberately. |
| A dependency was read | [PROV-DM](https://www.w3.org/TR/prov-dm/) distinguishes use from derivation. [noWorkflow](https://github.com/gems-uff/noworkflow) already targets provenance in Python scripts. [DataLad run](https://docs.datalad.org/en/stable/generated/man/datalad-run.html) can record commands and results, with documented exceptions. The [interrupted calculation](handoff.md) spells out the narrower question. |

One early assertion that an exit code universally contains one byte was wrong. Compare Linux [`WEXITSTATUS`](https://man7.org/linux/man-pages/man2/waitpid.2.html) with [GetExitCodeProcess](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getexitcodeprocess) and the Windows [DWORD definition](https://learn.microsoft.com/en-us/windows/win32/winprog/windows-data-types). Neither width encodes the application's purpose. Python's `check=True` raises for nonzero status by design. The caller can select a more specific interpretation.

## Numerical work

[NumPy broadcasting](https://numpy.org/doc/stable/user/basics.broadcasting.html) can avoid materializing expanded inputs, yet some expressions use large intermediate arrays. [`numpy.vectorize`](https://numpy.org/doc/stable/reference/generated/numpy.vectorize.html) is a convenience interface implemented essentially as a loop. Timing an entire workflow without identifying where work and allocation happen tells us little about the cost of scripting.

The [Python array API](https://data-apis.org/array-api/latest/design_topics/data_interchange.html) and [DLPack's Python specification](https://dmlc.github.io/dlpack/latest/python_spec.html) already address shared data. Copies, lifetimes, device compatibility, mutation and synchronization matter. Representation alone cannot promise a faster calculation. No performance result for Emperor has been obtained.

## Research limits

These sources are a selection. The [maintenance cases](maintenance.md) address version changes, implementation choices and the difference between an available fact and a requirement. The [human and AI studies](studies.md) address different populations and outcomes. A claim of novelty would require a much broader search.
