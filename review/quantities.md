# What did the calculation measure?

Two Python libraries can return the same mean from the same observations even though that mean is impossible for the quantity requested. The argument below uses the documented defaults. A separate execution confirmed the example. It provides no estimate of how often the mistake occurs.

## Three occasions, two instruments

Two instruments measure values in the same unit on a scale from 0 to 10, inclusive. We want the mean of A minus B over **all three** occasions, weighted equally. Each instrument is missing one reading. There is no other information about the missing values.

| Occasion | A | B | A − B |
|---|---:|---:|---:|
| 1 | 4 | unknown x | 4 − x |
| 2 | 7 | 3 | 4 |
| 3 | unknown y | 9 | y − 9 |

The requested answer is `(y − x − 1) / 3`. Its exact possible range is **[−11/3, 3]**. The endpoints are attained at (x, y) = (10, 0) and (0, 10). For real-valued readings the full interval is attainable by interpolation. No assumption about the probability of missingness enters this bound.

Now give each instrument its own list of the two observed numbers, in time order. For indexed operations use unique integer indexes for the occasions, on the same named dimension. Assume ordinary real numeric data, standard defaults and no other missing entries.

| Operation | Result | What the operation answers |
|---|---:|---|
| Subtract two ordinary unlabelled arrays by position, then average | −0.5 | Mean of 4 − 3 and 7 − 9. The pairs refer to different occasions. |
| Subtract indexed xarray objects, then average | 4 | The only shared occasion is 2. |
| Subtract indexed pandas Series, then take the default mean | 4 | The difference has three indexes. Only the middle entry is present. |

[NumPy](https://numpy.org/doc/stable/user/basics.broadcasting.html) pairs compatible dimensions by position. [xarray](https://docs.xarray.dev/en/stable/user-guide/computation.html#automatic-alignment) normally aligns arithmetic to the intersection of the indexed coordinates. [pandas](https://pandas.pydata.org/docs/user_guide/dsintro.html) retains the union here. Its [default Series mean](https://pandas.pydata.org/docs/reference/api/pandas.Series.mean.html) omits missing values.

The two 4s agree because they use the same one pair. Both exceed the largest possible three-occasion mean. The unlabelled answer lies inside the possible range, but its method supplies no evidence that it is the requested answer. If the question were about shared occasions alone, 4 would be correct.

## Controls that change the conclusion

- Require equal indexes. [xarray's exact join](https://docs.xarray.dev/en/stable/generated/xarray.align.html) can reject the unequal inputs. Asking pandas to include missing values in the mean will expose the missing result here.
- Now give both instruments only occasion 2. Their indexes agree, and their shared data are complete. Both controls can accept the reduced sample. Only a comparison against the intended occasions detects the omission.
- Supply all three occasions to both instruments, with x = 0 and y = 10. Pairing by occasion gives 3. This checks the upper endpoint, irrespective of display order.

Before relying on a scalar, identify the population the user specified, which observations contributed and which rule applies to omissions. A result with the expected type, range and agreement across libraries can still be unjustified.

## A real conversion boundary

In [Photutils](https://github.com/astropy/photutils/commit/e08c67a68771ac1dce6c208714c075eb9bc10181), the project documented that conversion of profile radii silently dropped units. The [changed validator](https://github.com/astropy/photutils/blob/e08c67a68771ac1dce6c208714c075eb9bc10181/photutils/profiles/core.py#L89-L110) refuses an Astropy quantity before converting the input. It expects plain pixel values. This covers a known class of inputs. The library cannot tell from the number 2 alone whether a caller intended pixels or arcseconds.

For a uniform scale of 0.5 arcseconds per pixel, a radius of two arcseconds would correspond to four pixels. Treating its magnitude as two pixels would halve the radius. This is an illustration, with no identified error in a published observation.

[NumPy's array protocols](https://numpy.org/doc/stable/user/basics.interoperability.html) offer multiple routes for another object to participate in an operation. They do not imply every object must silently lose its metadata. Likewise, [xarray distinguishes dimension names and coordinates from arbitrary attributes](https://docs.xarray.dev/en/stable/get-help/faq.html). Storing a unit string as an attribute gives no automatic guarantee of unit conversion. [Pint-xarray](https://pint-xarray.readthedocs.io/en/stable/creation.html) offers explicit support for quantities.

## What remains unknown

In [McKeever and colleagues' exploratory study](https://onlinelibrary.wiley.com/doi/full/10.1002/spe.2926), 91 practitioners responded to a survey about units. Around 38% of nonadopters and 46% of adopters reported interference with existing code. This is a reason to examine the cost of crossing a boundary. It does not identify why a given researcher uses unlabelled arrays, or establish that speed is the deciding factor.

We found concrete ways to lose information and existing ways to detect them. The remaining question is whether a person or AI doing real work can consistently determine which checks apply without imposing unnecessary work on tasks with different requirements.
