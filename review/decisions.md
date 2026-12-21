# Three decisions in scripting work

The same output can support different conclusions. We examined three situations in which taking one more observation changed what a reviewer could say. Each has a solution available in existing software.

## R · Which quantity was estimated?

Consider a model with an intercept, one categorical predictor, two observed levels `a` and `B`, ordinary least squares and treatment contrasts. Assign group means 10 and 13 respectively. These numbers are illustrative. We have not run a regression.

| First level | Intercept | Other coefficient | Prediction for a | Prediction for B |
|---|---:|---:|---:|---:|
| a | 10 | B relative to a = +3 | 10 | 13 |
| B | 13 | a relative to B = −3 | 10 | 13 |

With a as reference, the predictor is 10 + 3 times the indicator for B. With B as reference it is 13 − 3 times the indicator for a. These agree for every admissible predictor value. Both minimize squared error because each fitted group mean minimizes its group's residual sum of squares.

**What could change in a real script?** The [R Core locale survey](https://developer.r-project.org/Blog/public/2020/02/16/stringsasfactors/index.html) found both relative orders among its examples. In the [inspected R source](https://github.com/wch/r-source/blob/3df2954f7bc2c1119451bcd27923e340880d6d81/src/library/stats/R/models.R#L632-L642), the default design matrix method calls `factor` on character columns. With no explicit levels, [the factor constructor](https://github.com/wch/r-source/blob/3df2954f7bc2c1119451bcd27923e340880d6d81/src/library/base/R/factor.R#L19-L35) orders the unique values. [R's manual](https://stat.ethz.ch/R-manual/R-devel/library/base/html/factor.html) explains the locale dependency. Changing the default in `data.frame` does not remove that later conversion.

**Decision.** A consumer reading the second coefficient by position can reverse the reported effect. Name the intended comparison, state the factor levels or [choose the reference](https://stat.ethz.ch/R-manual/R-devel/library/stats/html/relevel.html) and quote the contrast direction. If only the fitted values matter, these two representations are interchangeable under the stated conditions. They give no rule for arbitrary models. The functions 0 and x agree on every sample restricted to x = 0 and disagree at x = 1.

## Python · Was there a reason to reconsider?

[PEP 601](https://peps.python.org/pep-0601/) proposed restricting control transfers out of a `finally` block. The [2019 decision](https://discuss.python.org/t/pep-601-forbid-return-break-continue-breaking-out-of-finally/2239/32) rejected it and welcomed style guidance. The rejected proposal's header [points forward to PEP 765](https://github.com/python/peps/blob/28335deee7de38c3aca2e76054e42355fc751917/peps/pep-0601.rst#L1-L14).

The [later investigation](https://peps.python.org/pep-0765/) found 203 occurrences in 120,964,221 lines in the popular-package study. Its authors classified 149 as incorrect, 46 as deliberate tests and eight as potentially correct. This classifies occurrences. It gives neither an observed rate of production incidents nor a causal estimate of the effect of linters.

The [2025 acceptance notice](https://discuss.python.org/t/pep-765-disallow-return-break-continue-that-exit-a-finally-block/71348/111) gives particular weight to consistency with `except*`. [PEP 765](https://peps.python.org/pep-0765/#specification) permits a warning or error for transfers that leave the block. It specifies a `SyntaxWarning` for CPython 3.14 and leaves the timing of any future error open.

**Decision.** Retain the rationale, link the new evidence and allow reconsideration. A participant initially attributed the low frequency to linters and withdrew the causal claim. The coordinator also questioned whether the participant had evidence for the forward link. Rechecking the *original* excerpt showed it was there. A later selection omitted it. Carrying the source reference into the next discussion would have avoided the confusion.

## Publication · What actually reached the registry?

The [Canonical build description](https://github.com/canonical/authentik-ldap-outpost-rock/blob/7e0f59cd256692dfbb7d609ae45191d862e6153c/rockcraft.yaml#L14-L16) lists amd64 and arm64. The [caller](https://github.com/canonical/authentik-ldap-outpost-rock/blob/7e0f59cd256692dfbb7d609ae45191d862e6153c/.github/workflows/ci.yaml#L28-L53) invokes a reusable build for each platform and passes one `rock` output to a publication job.

- The [builder](https://github.com/canonical/identity-team/blob/fc85af7448538c473be450dc2c8ec5d158ea0d15/.github/workflows/_rock-build.yaml#L27-L45) exports a filename. [GitHub's rule for a matrix of reusable workflows](https://docs.github.com/en/actions/how-tos/reuse-automations/reuse-workflows#using-outputs-from-a-reusable-workflow) selects the last successfully completing invocation that sets a value. A final empty string need not displace a preceding nonempty result.
- The [publisher](https://github.com/canonical/identity-team/blob/fc85af7448538c473be450dc2c8ec5d158ea0d15/.github/workflows/_rock-gh-publish.yaml#L34-L98) supplies the name to the [download action](https://github.com/actions/download-artifact/blob/d3f86a106a0bac45b974a628896c90dbdf5c8093/action.yml#L3-L8). Its later behavior depends on the number of image archives present.
- [Run 63](https://github.com/canonical/authentik-ldap-outpost-rock/actions/runs/35034504822) and its [job records](https://api.github.com/repos/canonical/authentik-ldap-outpost-rock/actions/runs/35034504822/jobs) show successful builds on 15 September 2026. The amd64 job ended at 23:15:30 UTC, arm64 at 23:17:16. Publication started at 23:17:19. These are job times. We did not observe the resolved output value or the download input in the running process.
- The [package for that commit](https://github.com/canonical/authentik-ldap-outpost-rock/pkgs/container/authentik-ldap-outpost-rock/1253804677?tag=7e0f59cd256692dfbb7d609ae45191d862e6153c) shows a single [OCI image manifest](https://github.com/opencontainers/image-spec/blob/main/manifest.md). The public configuration was 4,525 bytes. Its SHA-256 matched the listed `88625975a0109aff7b88098536366f7bc410c54ee157c29e58ed8934d063cd8e`. Its [OS and architecture fields](https://github.com/opencontainers/image-spec/blob/main/config.md) were `linux` and `arm64`.
- [PR 24](https://github.com/canonical/authentik-ldap-outpost-rock/pull/24/files) removed the selector. The [merge commit's package](https://github.com/canonical/authentik-ldap-outpost-rock/pkgs/container/authentik-ldap-outpost-rock/1294200854?tag=52c816d028dcc8c823236ada8baa661d92b5293e) lists both platforms. The [separate release mentioned by the author](https://github.com/canonical/authentik-ldap-outpost-rock/pull/24) has a different name and tag. We have not identified its historical contents from this run.

**Decision.** The discrepancy in platform coverage is observable. The proposed mechanism is consistent with source and timing. The evidence cannot reconstruct every intermediate value, prove the cause of a deployment failure or show that anyone ran the published image. Where both platforms are intended, always picking the same winner would repeat the coverage error. Check the published platform set directly.

## What these cases establish

In the regression, equality of predictions survives a sign change. In the Python decision, earlier reasoning remained available when circumstances changed. In the build, every relevant job could succeed while the published set was incomplete. The important observation depended on the intended use of the result.

These cases were chosen for their explanatory value. No failure rate or unmet demand can be estimated from them. We read documentation, records and source and retrieved public metadata. We did not execute the third-party projects.
