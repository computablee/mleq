# Experiment: lapse-tolerant likelihood

Idea: real listeners sometimes answer at random (a moment's inattention). A probit
likelihood takes every answer as a noisy judgement, so a confident-looking random answer
can pull the model. The variant (METHODOLOGY.md § 14) lets a share ε of answers be coin
flips: P(win) = ε/2 + (1 − ε)·Φ(z), with ε fixed or chosen by evidence.

## Result: no gain, not adopted

24 simulated runs each, typical listener, remaining audible error (lower is better).
"Lapsing listener" answers at random 10% of the time. Ranking = 4 EQs, half the trials.

| Ideal / length / trials | Steady listener, current model | Lapsing, current model | Lapsing, ε = 0.08 | Lapsing, ε learned |
|---|---|---|---|---|
| Bassy, Short, A/B | 0.34 | 0.39 | 0.41 | 0.36 |
| Bassy, Short, ranking | 0.34 | 0.36 | 0.35 | 0.34 |
| Bassy, Medium, A/B | 0.25 | 0.27 | 0.31 | 0.27 |
| Bassy, Medium, ranking | 0.21 | 0.27 | 0.24 | 0.26 |
| Bright, Short, A/B | 0.14 | 0.17 | 0.19 | 0.18 |
| Bright, Short, ranking | 0.12 | 0.17 | 0.16 | 0.18 |
| Bright, Medium, A/B | 0.15 | 0.18 | 0.17 | 0.20 |
| Bright, Medium, ranking | 0.11 | 0.17 | 0.16 | 0.17 |

- Lapses cost the current model about 0.02–0.06.
- A fixed ε = 0.08 helps rankings a little (0.01–0.03) and hurts A/B (up to 0.04).
- A learned ε comes out at 0.02–0.05 (true value 0.1) and changes nothing beyond noise.
- With a steady listener, a learned ε stays near 0 (≤ 0.02) and costs nothing
  (0.25 / 0.22 / 0.34 / 0.34 / 0.14 / 0.11 / 0.14 / 0.12, same as the current model).

Why it doesn't help much: the model already chooses its preference scale σf by evidence,
and a smaller σf is the same as more judgement noise, which absorbs most of what lapses
do. A lapse model would matter more for a listener whose lapses are rare but large (a
long streak of random answers), which the fake listener doesn't produce. Ranking
sessions stay ahead of A/B with lapses too.
