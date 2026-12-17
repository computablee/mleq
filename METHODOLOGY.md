# Individual Headphone Equalization by Preferential Bayesian Optimization over Blind Ranking Trials

## Abstract

This document gives the complete method by which MLEQ derives a parametric headphone equalization (EQ) from a listener's blind judgements on their own music. The search space is a staged parametric EQ, a cascade of second-order peaking and shelving filters whose free parameters grow in three stages. Each candidate EQ is represented by its magnitude response, and candidates are compared through a weighted, level-independent perceptual distance between responses. The listener's preference is modelled by a Gaussian process over response curves. The process is fitted to pairwise comparisons with a probit likelihood by Laplace approximation, and has an optional per-recording component. Each trial presents the current best EQ and up to three challengers, chosen by an upper-confidence-bound criterion from a pool of mutations. A hidden low anchor sometimes takes one challenger's place. The listener ranks all presented versions, ties allowed, and the ranking is converted into weighted pairwise comparisons. The method also covers: an adaptive estimate of the listener's discrimination threshold; repeated trials that measure answer consistency; stage progression with early stopping; identification of several distinct, equally preferred profiles; model-based pruning of ineffective filters; and blind verification of the result against no EQ. Every constant needed for an independent implementation is stated.

## 1. Notation

| Symbol | Meaning |
|---|---|
| $f_s$ | Sample rate |
| $\mathbf{x}$ | A candidate EQ (a list of filters) |
| $c(\mathbf{x}) \in \mathbb{R}^{G}$ | Magnitude response of $\mathbf{x}$ in dB on the analysis grid (§3.1) |
| $d(\mathbf{x}, \mathbf{x}')$ | Perceptual distance between two candidates, in dB (§3.2) |
| $g(\cdot)$ | Latent preference (utility) of the listener |
| $\sigma_f, \ell, \rho$ | GP signal scale, length scale (dB), per-song scale ratio |
| $\theta_J$ | Running estimate of the listener's just-noticeable difference (JND), in dB of $d$ |
| $\Phi, \varphi$ | Standard normal CDF and PDF |
| $\mathcal{N}$ | A standard normal draw |
| $\mathcal{U}(a,b)$ | A uniform draw on $[a,b)$ |
| $\mathrm{B}(p)$ | A Bernoulli draw with success probability $p$ |

## 2. Equalizer Parameterization

### 2.1 Filters

Every filter is a second-order IIR section from the RBJ Audio EQ Cookbook, of kind *peaking*, *low shelf* or *high shelf*. Each has a centre or midpoint frequency $F$, a gain $G$ in dB and a quality factor $Q$. With

$$A = 10^{G/40},\quad \omega_0 = 2\pi F/f_s,\quad \alpha = \frac{\sin\omega_0}{2\max(Q, 0.01)},$$

and $F$ clamped to $[1, 0.49 f_s]$, the unnormalised coefficients are:

- **Peaking:** $b = (1+\alpha A,\ -2\cos\omega_0,\ 1-\alpha A)$, $a = (1+\alpha/A,\ -2\cos\omega_0,\ 1-\alpha/A)$.
- **Low shelf**, with $s = 2\sqrt{A}\,\alpha$:
  - $b_0 = A[(A+1)-(A-1)\cos\omega_0+s]$
  - $b_1 = 2A[(A-1)-(A+1)\cos\omega_0]$
  - $b_2 = A[(A+1)-(A-1)\cos\omega_0-s]$
  - $a_0 = (A+1)+(A-1)\cos\omega_0+s$
  - $a_1 = -2[(A-1)+(A+1)\cos\omega_0]$
  - $a_2 = (A+1)+(A-1)\cos\omega_0-s$
- **High shelf**, the same with the signs of the $(A-1)\cos\omega_0$ terms and of $b_1$, $a_1$ reversed:
  - $b_0 = A[(A+1)+(A-1)\cos\omega_0+s]$
  - $b_1 = -2A[(A-1)+(A+1)\cos\omega_0]$
  - $b_2 = A[(A+1)+(A-1)\cos\omega_0-s]$
  - $a_0 = (A+1)-(A-1)\cos\omega_0+s$
  - $a_1 = 2[(A-1)-(A+1)\cos\omega_0]$
  - $a_2 = (A+1)-(A-1)\cos\omega_0-s$

All coefficients are divided by $a_0$. A shelf's $F$ is its midpoint, where it reaches half its gain in dB.

An EQ's magnitude response is the sum over its filters of $10\log_{10}|H(e^{j\omega})|^2$. For audio, the filters are run as cascaded transposed-direct-form-II biquads in double precision, one state per channel, followed by a scalar gain. Filters with $|G| \le 10^{-6}$ dB are omitted.

### 2.2 Genes and ranges

A candidate is a list of *genes*. Each gene holds one filter and closed ranges for gain, frequency and $Q$; a degenerate range (equal bounds) means that parameter is fixed. Genes are of three kinds: *template* genes (Table 1), *imported* genes (§2.5) and *structural* genes (§2.4). Gene order is always template, then imported, then structural.

**Table 1.** Template genes. Frequencies are in Hz. A single value means fixed; a range means free.

| # | Type | Initial $F$, $Q$ | Gain range (dB) | Stage 1: $F$ / $Q$ | Stage 2: $F$ / $Q$ | Stage 3: $F$ / $Q$ |
|---|---|---|---|---|---|---|
| 1 | Low shelf | 105, 0.71 | −9…9 | 105 / 0.5–1.0 | 105 / 0.5–1.0 | 60–200 / 0.5–1.0 |
| 2 | Peak | 3000, 0.8 | −7.5…7.5 | 3000 / 0.8 | 3000 / 0.8 | 2000–4500 / 0.5–1.5 |
| 3 | High shelf | 6000, 0.71 | −9…9 | 6000 / 0.5–1.0 | 6000 / 0.5–1.0 | 4000–12000 / 0.5–1.0 |
| 4 | Peak | 250, 1.2 | −5…5 | — | 180–350 / 1.2 | 150–400 / 0.7–3.0 |
| 5 | Peak | 1000, 1.2 | −4…4 | — | 700–1500 / 1.2 | 600–1800 / 0.7–3.0 |
| 6 | Peak | 4500, 2.0 | −6…4 | — | 3500–6000 / 2.0 | 3000–6500 / 0.7–4.0 |
| 7 | Peak | 7500, 2.5 | −6…4 | — | 6000–10000 / 2.5 | 5500–11000 / 0.7–4.0 |

All template gains start at 0 dB. A candidate in stage $s$ carries the template genes of stage $s$. When a saved session is loaded, every candidate is re-extended to the session's current stage (§2.3), so its genes take the current template ranges; values are unchanged.

### 2.3 Stages

**Table 2.** Mutation settings per stage. $\sigma_G$ is in dB, $\sigma_F$ in octaves, $\sigma_Q$ in $\log_2 Q$. *New from* is the index of the first gene introduced in that stage.

| Stage | $\sigma_G$ | $\sigma_F$ | $\sigma_Q$ | Max. structural genes | New from |
|---|---|---|---|---|---|
| 1. Tonal balance | 2.0 | 0 | 0.3 | 0 | 0 |
| 2. Regions | 1.6 | 0.2 | 0.3 | 0 | 3 |
| 3. Refinement | 1.0 | 0.15 | 0.3 | 3 | 7 |

**Stage extension.** To move a candidate into stage $s$:

1. Rebuild the template of stage $s$.
2. Copy the old template genes' filters onto the first genes of the new template, then fold each into its (wider) ranges (§2.4).
3. Re-create imported genes with stage-$s$ ranges, keeping their current filter values (folded).
4. Append the structural genes unchanged.

New genes are at 0 dB, so the response, and therefore every distance and the fitted model, is unchanged by extension.

### 2.4 Variation operators

**Range folding.** A parameter outside its range is brought back by reflection, never by clamping. Reflection happens in the linear domain for gain and in $\log_2$ for frequency and $Q$. With width $w = hi - lo$ and $y = (x - lo) \bmod 2w$ (Euclidean remainder), the result is $lo + y$ if $y \le w$, else $lo + 2w - y$. Values already in range are left untouched. A degenerate range returns $lo$.

**Perturbation** of a gene at scale $\kappa$:

- $G \leftarrow G + \mathcal{N}\sigma_G\kappa$.
- $F \leftarrow F \cdot 2^{\mathcal{N}\sigma_F\kappa}$, only if the frequency range is non-degenerate and $\sigma_F > 0$.
- $Q \leftarrow Q \cdot 2^{\mathcal{N}\sigma_Q\kappa}$, only if the $Q$ range is non-degenerate and $\sigma_Q > 0$.

The gene is then folded. A gene is *mutable* if its gain range is non-degenerate, or if its frequency (respectively $Q$) range is non-degenerate and the stage's $\sigma_F$ (respectively $\sigma_Q$) is positive.

**Mutation** of a genome with $n$ genes at scale $\kappa$:

1. Let $u$ be the stage's *new-from* index, or 0 if $u \ge n$.
2. If $u > 0$, genes at index $\ge u$ are perturbed with probability 0.6 and older genes with probability 0.2. Otherwise every gene is perturbed with probability $\max(2/n, 0.4)$.
3. One *forced* gene is always perturbed. If $u > 0$ and some mutable gene has index $\ge u$, then with probability 0.7 the forced gene is drawn uniformly from those; otherwise it is drawn uniformly from all mutable genes.
4. **Structural step.** Let $m$ be the number of structural genes.
   - If $m <$ the stage maximum and $\mathrm{B}(0.15)$: append a peaking gene with
     - $F = 80 \cdot 2^{\mathcal{U}(0,\ \log_2(14000/80))}$
     - $Q \sim \mathcal{U}(1.5, 6)$
     - $G = \mathcal{N} \cdot 2.5 \cdot \max(\kappa, 0.5)$
     - ranges $G \in [-5, 4]$, $F \in [80, 14000]$, $Q \in [1.5, 6]$; then fold it.
   - Otherwise, if $m > 0$ and $\mathrm{B}(0.08)$: remove one structural gene chosen uniformly.

**Revision** ("revisit") at scale $\kappa$ re-opens earlier decisions in later stages. It applies to the mutable genes with index below the stage's new-from index; in stage 1 there are none, and the operator yields nothing. One of these genes, chosen uniformly, is always perturbed, and each of the others with probability 0.5.

### 2.5 Imported starting EQ

The search may start from an existing EQ. Each imported filter becomes a gene whose ranges depend on the stage $s$:

- **Gain range:**
  - $s = 1$, or the filter is *locked*: fixed at the imported gain $G_0$.
  - Otherwise: $[\min(G_0, 0) - 3,\ \max(G_0, 0) + 3]$.
- **Frequency and $Q$ ranges:**
  - $s = 3$ and not locked: $F \in [F_0/2^{1/3},\ F_0 \cdot 2^{1/3}]$ and $Q \in [Q_0/1.5,\ 1.5\,Q_0]$.
  - Otherwise: fixed at $F_0$, $Q_0$.

When an imported file gives a bandwidth $N$ in octaves rather than $Q$, $Q = \sqrt{2^N}/(2^N - 1)$. Shelves without a $Q$ get $Q = 0.707$.

The *root* candidate is the stage-1 template (all 0 dB) plus the imported genes, if any.

## 3. Perceptual Representation

### 3.1 Analysis grid

Responses are evaluated at $f_s = 48$ kHz on a 1/12-octave grid from 20 Hz to 20 kHz: $f_i = 20 \cdot 2^{i/12}$ for $i = 0 \ldots 120$, so $G = 121$ points.

### 3.2 Distance

Frequencies are weighted by

$$w(f) = \begin{cases}0.5 & f < 40\text{ Hz}\\ 0.4 & f > 14\text{ kHz}\\ 1 & \text{otherwise.}\end{cases}$$

For two responses $a$ and $b$, let $\Delta_i = a_i - b_i$ and $\bar\Delta = \sum w_i \Delta_i / \sum w_i$. The distance is the weighted RMS of the level-removed difference:

$$d(a, b) = \sqrt{\frac{\sum_i w_i(\Delta_i - \bar\Delta)^2}{\sum_i w_i}}.$$

Because all presented stimuli are loudness matched (§4.1), a pure level offset has distance zero. $d$ is a weighted Euclidean seminorm, so the kernel built on it (§5.1) is positive semi-definite. Distances between all pairs of candidates are cached.

## 4. Stimulus Presentation

### 4.1 Loudness matching

Each musical excerpt has a long-term average power spectrum, estimated by Welch's method:

- **Frames:** mono downmix $(L+R)/2$; Hann window; $N = 8192$; hop $\max(\lfloor(T-N)/400\rfloor, N/2)$ samples for a track of $T$ samples.
- **Bands:** periodogram power summed into 1/24-octave bands centred on $20 \cdot 2^{k/24}$ Hz up to 20 kHz, with edges at $f_c \cdot 2^{\pm 1/48}$.
- **Narrow bands:** a band narrower than one bin takes the nearest bin's power times (band width / bin width).
- **Fallback:** a track shorter than $N$ samples, or with no power, uses equal power per band (pink).

The loudness of the excerpt through EQ $\mathbf{x}$ is

$$L(\mathbf{x}) = \sum_b P_b \prod_{\text{filters}} |H(f_b)|^2\, |K(f_b)|^2,$$

where $K$ is the ITU-R BS.1770 K-weighting. Its two parts are:

- a high shelf with $F = 1681.9744$ Hz, $G = 3.99984$ dB, $Q = 0.707175$ (RBJ, at 48 kHz);
- an analogue second-order high-pass with $|H|^2 = x^4/((1-x^2)^2 + (x/Q)^2)$, where $x = f/38.13547$ and $Q = 0.500327$.

Each stimulus is played with the gain

$$-8\text{ dB} + \left(-10\log_{10}\frac{L(\mathbf{x})}{L(\varnothing)}\right),$$

where the constant −8 dB is headroom for boosts. Filters are re-derived at the playback sample rate.

### 4.2 Switching

All stimuli of a trial (up to four) are processed continuously and in parallel from the same playback position, so filter states are always settled. Only the selected one is output. When the listener switches:

1. The output gain $\gamma = \tfrac12 - \tfrac12\cos(\pi\phi)$ falls as $\phi$ goes from 1 to 0 over 20 ms.
2. At $\phi = 0$ the output changes to the new stimulus.
3. $\phi$ rises back to 1 over 20 ms.

The result is a ~40 ms dip with no overlap between stimuli, after ITU-R BS.1116-3 §4.2, Note 1.

Seeking, loop wrap-around and loading a new trial's stimuli are done under a separate 8 ms linear fade to silence and back. For loops, the seek is issued one fade-length before the loop end.

### 4.3 Excerpts and listening protocol

- **Excerpts:** the excerpt loops; by default it is the first 10 s of the track, and the listener may move the loop. The listener uses several recordings (4–6 recommended) of different styles.
- **Song rotation:** after 12 answers on one recording (6 in ranking sessions), a change of recording is requested, except while a consistency check (§8) is pending, so that checks are answered on the recording of the trial they repeat.
- **Breaks:** cumulative active listening (playback running, not seeking or loading) is timed. After 20 minutes a break is requested; the listener may also start one at any time. A break pauses playback and suspends the trial, and its suggested length is the listening since the last break, at least 120 s. The count resets after a rest of that length, whether taken as an explicit break or as a pause.
- **Recorded with each answer, not used by the model:**
  - active listening time in seconds;
  - the number of switches between stimuli;
  - whether the recording was changed or scrubbed during the trial;
  - whether the playback volume was changed during the trial.

### 4.4 Hidden anchor

In some ranking trials (§7.5), one position plays an anchor instead of a challenger. The anchor is the EQ of the trial's first-listed candidate plus a high shelf at 3500 Hz, −15 dB, $Q = 0.71$, after the 3.5 kHz low anchor of ITU-R BS.1534-3. It is loudness matched like every stimulus and is not a model candidate.

## 5. Preference Model

### 5.1 Latent variables and prior

The latent preference for EQ $\mathbf{x}$ on recording $r$ is modelled as

$$g(\mathbf{x}, r) = f(\mathbf{x}) + h_r(\mathbf{x}),$$

with independent zero-mean Gaussian processes for $f$ and for each $h_r$:

$$\mathrm{cov}(f(\mathbf{x}), f(\mathbf{x}')) = k(\mathbf{x},\mathbf{x}') = \sigma_f^2 \exp\!\left(-\frac{d(\mathbf{x},\mathbf{x}')^2}{2\ell^2}\right), \qquad \mathrm{cov}(h_r(\mathbf{x}), h_r(\mathbf{x}')) = \rho^2 k(\mathbf{x},\mathbf{x}').$$

The fitted latent variables are the *nodes*: one per (candidate, recording) pair occurring in the data. When $\rho = 0$, or per-song modelling is off, the recording is dropped and there is one node per candidate. The prior covariance between nodes $(i, r)$ and $(j, r')$ is

$$K_{(i,r),(j,r')} = k(\mathbf{x}_i, \mathbf{x}_j)\,(1 + \rho^2\,[r = r']),$$

plus a diagonal jitter of $10^{-4}\sigma_f^2 + 10^{-6}$. Everything reported, used for trial selection, or exported uses the shared part $f$. The prior covariance between $f(\mathbf{x})$ and node $(j, r)$ is $k(\mathbf{x}, \mathbf{x}_j)$, since the $h_r$ are independent of $f$.

### 5.2 Likelihood

Each comparison is a tuple $(i, j, y, \omega)$: nodes $i$ and $j$, score $y \in \{1, \tfrac12, 0\}$ for $i$ (win, tie, loss), and weight $\omega$. With $z = (g_i - g_j)/\sqrt2$ (Thurstone Case V, unit noise per stimulus),

$$\log p = \sum \omega\left[y \log\Phi(z) + (1-y)\log\Phi(-z)\right].$$

A tie therefore contributes half a win each way, which pulls the two latent values together. For stability, $\log\Phi(z)$ and the inverse Mills ratio $\varphi(z)/\Phi(z)$ use the asymptotic series $-z/(1 - w(1 - w(3 - w(15 - 105w))))$, with $w = z^{-2}$, for $z < -8$.

Per comparison, the first derivative with respect to $z$ is $\omega[y\,r_+ - (1-y)\,r_-]$, where $r_\pm = \varphi(\pm z)/\Phi(\pm z)$. The second derivative is $\omega[-y\,r_+(z + r_+) - (1-y)\,r_-(-z + r_-)]$. Each comparison contributes $W$ terms of the form $w_{ij}(e_i - e_j)(e_i - e_j)^\top$, where $w_{ij} = -(\text{second derivative})/2$ and $e_i$ is the $i$-th unit vector.

### 5.3 Laplace approximation

With $K = LL^\top$ (Cholesky), the posterior mode $\hat g$ maximizes $\psi(g) = \log p(y\mid g) - \tfrac12 g^\top K^{-1} g$. It is found by Newton's method with the non-diagonal $W$ of preference likelihoods (Chu & Ghahramani, 2005):

1. Compute the gradient $\nabla$ and $W$. Terms with $w_{ij} \le 0$ are excluded from $M$.
2. Form $M = I + L^\top W L$ and its Cholesky factor $R$.
3. The full-step target is $g^{\ast} = L M^{-1} L^\top (W g + \nabla)$.
4. Try $g + t(g^{\ast} - g)$ with $t = 1, \tfrac12, \tfrac14, \ldots$ (at most 20 halvings), and accept the first step with $\psi$ not lower than before (tolerance $10^{-12}$).
5. Stop when no step is accepted, the maximum absolute change is $\le 10^{-7}$, or after 50 iterations.

The start is $g = 0$, or a warm start (§5.4).

**Evidence:**

$$\log Z \approx \log p(y\mid\hat g) - \tfrac12 \hat g^\top K^{-1}\hat g - \sum_i \log R_{ii}.$$

**Prediction** for a point with kernel vector $k_{\ast}$ against the nodes and prior variance $k_{\ast\ast}$: with $\alpha = K^{-1}\hat g$, $v = L^{-1}k_{\ast}$ and $u = R^{-1}v$,

$$\mu_{\ast} = k_{\ast}^\top\alpha, \qquad \sigma_{\ast}^2 = k_{\ast\ast} - v^\top v + u^\top u.$$

The posterior covariance between two points is $k_{xy} - v_x^\top v_y + u_x^\top u_y$, and the standard deviation of a difference is $\sqrt{\max(\sigma_x^2 + \sigma_y^2 - 2\,\mathrm{cov},\ 10^{-12})}$. For candidates, $k_{\ast\ast} = \sigma_f^2$.

### 5.4 Refitting and hyperparameters

The model is refitted after every answer. Initially $\sigma_f = 4$, $\ell = 1.25$ dB and $\rho = 0.35$.

**Re-selection.** Hyperparameters are re-selected when the number of answers $m$ is at least 4 and either no fit exists yet, $m$ is a power of two, or $m$ is a multiple of 40. At a re-selection:

1. Fit all 16 combinations of $\sigma_f \in \{2, 4, 8, 16\}$ and $\ell \in \{0.75, 1.25, 2, 3\}$ at the current $\rho$.
2. If per-song modelling is on and answers were given on more than one recording, fit $\rho \in \{0, 0.35, 0.7, 1.0, 1.5\}$ at the best $(\sigma_f, \ell)$.
3. The fit with the highest evidence is kept.

At other times the model is refitted at the current hyperparameters. Every fit is warm-started from the previous mode, matched by node and scaled by $\sigma_f^{\text{new}}/\sigma_f^{\text{old}}$; new nodes start at 0. After each fit, $\mu$ and $\sigma^2$ of $f$ are computed for every candidate.

## 6. Response Encoding

### 6.1 Pairwise (A/B) trials

The listener answers one of: prefer A, prefer B, different but no preference, or no audible difference. These become one comparison $(A, B, y, 1)$ with $y = 1$, $0$, $\tfrac12$ and $\tfrac12$ respectively, on the nodes of the recording in use. Pair trials in ranking sessions (checks, calibrations and fallbacks) are answered this way too.

### 6.2 Ranking trials

The listener assigns each presented position a place from 1 to $n$ (ties allowed), or declares all versions indistinguishable, which is encoded as all tied. A version can be placed only while it is the one being heard.

**Anchor.** Let the anchor be *detected* if every candidate is placed strictly better than it. The anchor itself enters no comparison.

**Conversion.** The $k$ candidates (anchor excluded) are broken into all $k(k-1)/2$ pairs. Each pair gets $y = 1$, $0$ or $\tfrac12$ by place, and weight

$$\omega = \frac{2}{k} \times \begin{cases}0.5 & \text{anchor present and not detected}\\ 1 & \text{otherwise.}\end{cases}$$

The total weight, $k - 1$, reflects that the pairs share one act of listening. Only the order is used; no interval information is inferred from places. No answer is ever discarded.

### 6.3 Discrimination threshold

$\theta_J$ starts at 0.35 dB and is clamped to $[0.15, 2]$ after every update. In each case below, $D$ is a distance between presented candidates and $\theta_J \leftarrow \theta_J + 0.35(D - \theta_J)$:

- **A/B, "no audible difference":** $D$ is the pair's distance, applied only if $D > \theta_J$.
- **A/B, any other answer:** $D$ is the pair's distance, applied only if $D < \theta_J$.
- **Ranking, "all the same":** $D$ is the largest pairwise distance among the candidates, applied only if $D > \theta_J$.
- **Ranking, otherwise:** $D$ is the smallest distance among candidate pairs placed differently, applied only if $D < \theta_J$.

## 7. Trial Selection

### 7.1 Overview

Each trial is one of the following, decided in this order:

1. A **consistency check**, if one is due (§8).
2. A **calibration** pair (§7.3).
3. A **regular trial**: a *parent* candidate plus challengers drawn from a pool (§7.4–7.5).

A presented trial persists until answered.

### 7.2 Parent

The current profiles $P_1 \ldots P_m$ are computed as in §10, with $P_1$ the best. *Development of another profile* is chosen with probability

- 0.3 in stage 1;
- 0 in later stages when $m = 1$;
- 0.1 in later stages otherwise.

If it is not chosen, the parent is $P_1$. If it is chosen:

- with $m > 1$, the parent is drawn uniformly from $P_2 \ldots P_m$;
- otherwise, it is the highest-rated candidate at distance $\ge 1.8$ dB from $P_1$ (1.5 × the profile radius), or $P_1$ if there is none.

### 7.3 Calibration

If the parent is not $P_1$, has met $P_1$ in fewer than 4 trials, and $\mathrm{B}(0.5)$ succeeds, the trial is the pair $(P_1, \text{parent})$ in random order.

### 7.4 Pool and acquisition

A pool of genomes is generated in the current stage:

- **Parent mutations:** 60, each at a scale drawn uniformly from $\{0.35, 0.7, 1.0, 1.5\}$.
- **Revisions:** up to 15 of the parent, each at a scale drawn uniformly from $\{0.5, 1.0\}$.
- **Only when not developing another profile**, and only once a model fit exists: for each of the three highest-rated candidates other than the parent, 15 mutations at scales from $\{0.5, 1.0\}$.
- **Only when not developing another profile:** 30 broad samples, each the root extended to the current stage and mutated three times in succession at scale 1.5.

Each pool member $\mathbf{x}$ is then screened:

1. When developing another profile, discard $\mathbf{x}$ if $d(\mathbf{x}, P_1) < 1.2$ dB.
2. If $d(\mathbf{x}, \text{parent}) < 1.2\,\theta_J$, set $\mathbf{x}$ aside as a fallback; the one farthest from the parent is kept.
3. Otherwise, score $\mathbf{x}$ by the upper confidence bound $\mu(\mathbf{x}) + 2\,\sigma(\mathbf{x})$ of the shared part, or by a uniform random number before any fit.

### 7.5 Challengers, anchor and order

The trial has $n$ positions: $n = 4$ in ranking sessions, $n = 2$ in A/B sessions. If $n > 2$, an anchor is included with probability 0.25, at a position drawn uniformly from $0 \ldots n-1$. This makes its presence and position unpredictable (ITU-R BS.1116-3 §2).

The number of challengers wanted is $n - 1$, minus one if there is an anchor. Challengers are taken greedily in descending score. Each is accepted only if its distance to every already accepted challenger is $\ge 1.2\,\theta_J$, so all presented candidates differ audibly.

**Fallbacks:**

- If no challenger is accepted, the trial is a pair of the parent and the fallback genome.
- If there is no fallback either, it is a pair of $P_1$ and a scale-1 mutation of $P_1$.
- If exactly one challenger is accepted and there is no anchor, the trial is a pair.

**Order.** Pairs are shown in random order. Otherwise the parent and challengers are shuffled uniformly (Fisher–Yates over all positions), and the anchor is inserted at its position (clamped to the list length). New challengers become candidates when presented.

## 8. Consistency Checks

A counter is advanced by every answered trial that is not itself a check. When it reaches 10, a check is due:

1. Collect eligible records among the last 40. Each must not be a check and must have been answered on the current recording.
   - A pair record with a strict preference yields the pair (loser, winner), i.e. its order swapped.
   - A ranking record whose best place is strictly better than its worst yields (worst, best). If several candidates share the best place, the first-listed is used; if several share the worst, the last-listed.
2. Draw one eligible record uniformly. Ranking-derived pairs are presented in random order.
3. Reset the counter.

When answered, the check counts as consistent if the same candidate is strictly preferred as before. A tie counts as inconsistent. Checks answered on a different recording from their original are not scored. Checks also enter the model as ordinary data.

## 9. Stages and Stopping

### 9.1 Budgets

**Table 3.** Trials per stage for A/B sessions. Ranking sessions multiply each finite budget by 0.5, rounded, with a minimum of 1.

| Length | Stages used | Stage 1 | Stage 2 | Stage 3 |
|---|---|---|---|---|
| Short | 1 | 80 | — | — |
| Medium | 2 | 60 | 100 | — |
| Long | 3 | 50 | 90 | 100 |
| Endless | 3 | 50 | 90 | unbounded |

The session advances to the next stage, if its length includes one, when the stage's budget is used or the stage has converged (§9.2). All candidates are then extended (§2.3). A session that has used its planned total may continue; if it is lengthened, later stages open.

### 9.2 Early stopping

At each regular trial that is not developing another profile, take the 10 highest-scoring pool members (§7.4). For each challenger $c$, compute the posterior probability that it beats the parent $b$ by a margin $\delta = 0.25$:

$$p_c = \Phi\!\left(\frac{\mu_c - \mu_b - \delta}{\mathrm{sd}(f_c - f_b)}\right).$$

If $\max_c p_c < 0.1$, a *quiet* counter is incremented; otherwise it is reset. It is also reset at each stage change. A stage has converged when it has at least 20 answers and at least 15 consecutive quiet trials. Convergence of the last stage marks the session as converged; the session may still continue.

## 10. Profiles

Candidates are sorted by $\mu$. The best is the first profile. Each following candidate $i$ is examined in order:

- The examination stops at the first candidate with $\mu_{best} - \mu_i > \max(\mathrm{sd}(f_{best} - f_i),\ 1.0)$.
- A candidate is accepted if its distance to every accepted profile is $\ge 1.2$ dB.
- At most 3 profiles are accepted.

## 11. Pruning

Before verification, each profile is simplified greedily, using predictions of the shared part $f$ from its response alone:

1. For every gene with $|G| \ge 0.05$ dB that is not locked, compute the predicted loss $\mu(\text{original}) - \mu(\text{gene at 0 dB})$.
2. If the smallest loss is $\le 0.1$, set that gene to 0 dB and repeat.

Losses are always measured against the original, unpruned response. Filters with $|G| < 0.05$ dB are omitted from the result.

## 12. Verification

The pruned profile is compared blind against no EQ, both loudness matched (§4.1):

- **Preference:** 5 trials with the EQ randomly assigned to A or B, answered as in §6.1, and tallied.
- **ABX:** 10 trials in which X is randomly the EQ or no EQ. With $k$ correct, the one-sided binomial p-value is $p = 2^{-10}\sum_{i=k}^{10}\binom{10}{i}$.

## 13. Output

**Preamp.** The preamp is $-\lceil 10\,B\rceil/10$ dB, where $B$ is the largest boost of the response, taken as at least 0 and evaluated on a 1/96-octave grid from 10 Hz to 22 kHz.

**Formats.** The filters are written as RBJ parametric sections (centre frequency, gain, $Q$) in the Equalizer APO, CamillaDSP and native formats. A graphic EQ is written as the response plus preamp at the 1/12-octave grid points (§3.1), rounded to whole hertz with duplicate frequencies removed.

## 14. Variant: Lapse-Tolerant Likelihood (Experimental)

The probit likelihood of §5.2 treats every answer as a noisy judgement. As a variant, answers may also be modelled as *lapses* (momentary inattention): with probability $\varepsilon$, the answer is a fair coin flip. The probability of a win at $z$ becomes

$$p(z) = \tfrac{\varepsilon}{2} + (1 - \varepsilon)\,\Phi(z),$$

and the log likelihood is $\sum \omega\left[y\log p(z) + (1-y)\log p(-z)\right]$. With $q(z) = (1 - \varepsilon)\,\varphi(z)/p(z)$, computed as $(1-\varepsilon)\,r_+\,\Phi(z)/p(z)$ with $r_+$ as in §5.2:

- the derivative of $\log p(z)$ is $q(z)$;
- the second derivative is $-z\,q(z) - q(z)^2$.

These replace $r_\pm$ and the second derivatives of §5.2. For $\varepsilon = 0$ the formulation reduces exactly to §5.2.

This likelihood is not log-concave, so each $W$ term is clipped to $w_{ij} \ge 0$ before use in both $M$ and the Newton target (§5.3). The evidence expression of §5.3 is unchanged, with the new likelihood.

**Selection of $\varepsilon$.** $\varepsilon$ is either fixed (the default is $\varepsilon = 0$, i.e. disabled) or chosen by evidence. When chosen, each hyperparameter re-selection (§5.4) runs as follows:

1. Run the $(\sigma_f, \ell)$ grid at the current $\varepsilon$ (initially 0).
2. Fit $\varepsilon \in \{0, 0.03, 0.08, 0.15\}$ at the best $(\sigma_f, \ell, \rho)$.
3. Run the $\rho$ step, if it applies, at the best $\varepsilon$.

The fit with the highest evidence over all three steps is kept, and $\varepsilon$ is held until the next re-selection. Predictions (§5.3), acquisition (§7.4), early stopping (§9.2), profiles (§10) and pruning (§11) use the latent posterior and are otherwise unchanged.

## 15. Constants

| Constant | Value |
|---|---|
| Analysis sample rate | 48 kHz |
| Analysis grid | 1/12 octave, 20 Hz–20 kHz |
| Distance weights | 0.5 below 40 Hz, 0.4 above 14 kHz |
| Headroom | −8 dB |
| Switch dip | 20 ms out + 20 ms in, raised cosine |
| Seek/load fade | 8 ms, linear |
| Default excerpt | first 10 s, looped |
| Initial JND $\theta_J$ / update rate / clamp | 0.35 dB / 0.35 / [0.15, 2] dB |
| Stage-1 gain ranges (bass shelf / presence / treble shelf) | ±9 / ±7.5 / ±9 dB |
| Challenger separation | $1.2\,\theta_J$ |
| Exploration weight (UCB) | 2.0 |
| $\sigma_f$ grid | 2, 4, 8, 16 |
| $\ell$ grid | 0.75, 1.25, 2, 3 dB |
| $\rho$ grid / initial | 0, 0.35, 0.7, 1.0, 1.5 / 0.35 |
| Profile radius / maximum profiles / minimum margin | 1.2 dB / 3 / 1.0 |
| Profile development share | 0.3 (stage 1), 0.1 (later) |
| Consistency check interval / look-back | 10 trials / 40 records |
| Ranking size / anchor share / anchor-miss weight | 4 / 0.25 / 0.5 |
| Ranking budget scale | 0.5 |
| Early stop: margin / probability / patience / minimum | 0.25 / 0.1 / 15 / 20 |
| Pruning tolerance | 0.1 |
| Song rotation | 12 A/B answers, 6 rankings |
| Break after | 20 min active listening |
| Verification | 5 preference + 10 ABX trials |
| Lapse rate $\varepsilon$: default / grid when learned | 0 / 0, 0.03, 0.08, 0.15 |

## References

1. R. Bristow-Johnson, "Cookbook formulae for audio EQ biquad filter coefficients."
2. W. Chu and Z. Ghahramani, "Preference learning with Gaussian processes," *Proc. ICML*, 2005.
3. E. Brochu, N. de Freitas and A. Ghosh, "Active preference learning with discrete choice data," *Proc. NIPS*, 2007.
4. ITU-R BS.1116-3, "Methods for the subjective assessment of small impairments in audio systems," 2015.
5. ITU-R BS.1534-3, "Method for the subjective assessment of intermediate quality level of audio systems," 2015.
6. ITU-R BS.1770-4, "Algorithms to measure audio programme loudness and true-peak audio level," 2015.
7. L. L. Thurstone, "A law of comparative judgment," *Psychological Review* 34, 1927.
8. F. A. Wichmann and N. J. Hill, "The psychometric function: I. Fitting, sampling, and goodness of fit," *Perception & Psychophysics* 63(8), 2001.
