# Experiment: line (slider) trials

Idea (Koyama et al. 2017, "Sequential line search"): instead of choosing between fixed
EQs, drag along a line from the best EQ through the most promising challenger, extended
half a length past each end, and stop where it sounds best. The chosen point beats the
line's ends and the two EQs it was built from (see METHODOLOGY.md § 14).

## Result: worse than A/B, not pursued

24 simulated runs each, typical listener, remaining audible error (lower is better):

| Ideal / length | A/B, all trials | Slider, 50% | Slider, 100% | Slider, 100%, weight 0.5 |
|---|---|---|---|---|
| Bassy, Short | 0.34 | 0.41 | 0.37 | 0.34 |
| Bassy, Medium | 0.25 | 0.52 | 0.49 | 0.38 |
| Bright, Short | 0.14 | 0.23 | 0.18 | 0.12 |
| Bright, Medium | 0.15 | 0.46 | 0.35 | 0.26 |

Even with as many trials as A/B, line trials lose on Medium. Halving the weight of their
comparisons helps a lot, which suggests the encoding claims more certainty than one
drag deserves: the four "chosen beats reference" comparisons share one noisy judgement
(the simulated listener's error is a tilt along the whole slider), and the extended
ends are often far outside anything the listener would choose, so beating them teaches
little. Possible next steps, if revisited: encode a line trial as a single comparison
against its nearer neighbours only, shorter extensions, or the projective-likelihood
treatment of Mikkola et al. (ICML 2020), which models the choice along the line
directly instead of as pairs.

The simulated slider listener is also the least validated part of the fake listener:
real slider behaviour (overshoot, anchoring on the start position) may differ.
