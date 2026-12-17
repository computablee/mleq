# MLEQ

Find an EQ for your headphones by ear. You listen to your own music through four
unlabelled, loudness-matched EQs, A to D, and rank them by which you'd rather keep
listening to. Each ranking refines a statistical model of your taste, which picks the
most informative next four. (Simpler A/B trials, two EQs at a time, are also available.)
When you're happy, the app verifies the result blind
against no EQ and exports it for Equalizer APO and other parametric EQ hosts.

## Building and running

Requires Rust (stable). On macOS with Homebrew's keg-only `rustup`:

```bash
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
```

Build the app:

```bash
cargo app
```

On macOS this produces `target/release/MLEQ.app` (with an icon and an ad-hoc
code signature), which you can double-click, drag to the Dock, or install into
`~/Applications`:

```bash
cargo app --install
```

On Windows and Linux, `cargo app` builds the release executable (`target/release/geq-app`,
`.exe` on Windows; no console window in release builds). `cargo app` is an alias for a
small `xtask` helper: Cargo has no post-build hooks, so plain `cargo build` can't create
the bundle.

For development: `cargo run --release -p geq-app`. Use `--release`: decoding and
resampling whole tracks is slow in debug builds.

### Platforms

| | macOS | Windows | Linux |
|---|---|---|---|
| Tuning app (UI, playback, decoding, export) | Built and run | Type-checks (`cargo check --target x86_64-pc-windows-msvc`), not yet run | Should work; needs `libasound2-dev` (ALSA) to build; untested |
| Double-clickable bundle | `.app` via `cargo app` | plain `.exe` | plain binary |
| Applying the EQ system-wide | Planned (Core Audio process taps); for now a third-party EQ app | Equalizer APO / Peace | EasyEffects / CamillaDSP |

Everything is pure Rust (eframe/egui, cpal, symphonia, rfd) except each OS's own audio
and windowing system.

## Using it

1. **Pick music.** Open a folder (searched recursively) or a single file, then click a
   track. The player has play/pause, a seek bar, an A–B loop and a volume slider.
   A new track loops its first 10 seconds; move the loop to a passage you know well.
   Short loops work best: judgements rely on short-term memory, so the standards for
   this kind of test (ITU-R BS.1534) recommend excerpts of about 10 seconds. Set the
   volume before you start and leave it: loudness changes what sounds best (changes
   are recorded with the answer). Have 4–6 familiar tracks of
   different styles ready: you'll switch between them during the session.
2. **Choose a session length.** It also sets how detailed the EQ gets (see the stages
   below): Short (~20 min) tunes the broad tonal balance only, Medium (~40 min) adds
   bands, Long (~60 min, fine across several sittings) and Endless use all three
   stages. Choose **ranking** trials (the default: 4 EQs at a time, half as many trials)
   or **A/B** trials (two at a time, 80 / 160 / 240 of them). When a session reaches its planned length you can keep
   going, which moves on to the more detailed stages. The session is saved after every
   answer and can be resumed (not across app versions that change the search).
3. **Optionally, start from an EQ you already have.** Import an Equalizer APO / AutoEQ /
   Peace parametric `.txt` (`PK`, `LSC`/`HSC`, `LS`/`HS`, `BW Oct` widths) or an MLEQ
   `.json`. Its filters stay fixed in stage 1 while broad balance is tuned on top (so
   a Short session always keeps them as they are), become adjustable ±3 dB (down to 0)
   in stage 2, and can shift up to a third of an
   octave and change Q in stage 3. Tick **Keep imported filters exactly as they are** to
   lock them, e.g. peak fixes you trust from sine sweeps. Either way, new filters are added
   around them. GraphicEQ files can't be imported yet.
4. **Rank or compare.** The question is always *which would you rather keep listening
   to for an hour?*

   **Ranking trials** offer A, B, C and D. Switch between them as often as you like
   (`A`–`D`, `Space` for the next), and while listening to one, give it its place with
   `1`–`4` (1 = best) or the buttons; only the one you're hearing can be placed, so
   every place is given while listening. Ties are fine: give two the same place when you
   can't choose between them. `Enter` submits; **They all sound the same** is for when
   you can't hear any difference. One trial in four hides a deliberately worse version
   among them (treble cut, like the low anchor of a MUSHRA test). You aren't told which,
   and it doesn't enter the EQ, but it's a check: when it isn't ranked last, the model
   trusts that trial less, and the stats line shows how often you spot it.

   **A/B trials**: switch between A and B (`A`, `B`, `Space`), then answer:
   - `1` prefer A, `2` prefer B
   - `3` **different, no preference**: you hear a difference but like both equally
   - `4` **can't hear a difference**

   Judge for long-term listening, not for which sounds more impressive. In quick
   switching, the brighter, leaner version tends to sound "clearer" and win, even when
   it becomes fatiguing over an evening.

   **Take a break when asked.** After 20 minutes of listening the app suggests a
   break at least as long (ears tire, and judgements drift with them); **Take a break**
   starts one at any time, pausing playback and timing the rest. Progress is saved, so
   you can also stop and resume later.

   **Switch songs when asked** (every 12 A/B answers or 6 rankings). Every recording has its own tonal
   quirks (it was mixed on different speakers and headphones), so what sounds best
   really does change from song to song: on a harsh recording you may want less treble
   than on a mellow one. That's expected, not inconsistency. The model learns that
   per-song part separately, and your EQ is built from what you like across all songs.
   When your answers settle, the app moves on to the next stage early, or, in the last
   stage, says that more comparisons are unlikely to help, so a session can finish
   before its planned length.
5. **Verify** the winner against no EQ (filters that make no worthwhile difference are
   removed first, so what you verify is what you export): 5 blind preference trials, then a 10-trial ABX
   test with the probability of having scored that well by guessing.
6. **Export** to:
   - Equalizer APO / Peace / AutoEQ `ParametricEQ.txt` (`LSC`/`PK`/`HSC` filters + preamp)
   - `GraphicEQ:` (Equalizer APO, Wavelet)
   - CamillaDSP (v3) YAML
   - MLEQ JSON

`P` toggles playback anywhere.

## How the search works

The search is *preferential Bayesian optimisation*. A Gaussian-process model of your
preference is fitted to all your answers so far, and each comparison is chosen to be as
useful as possible:

- **The model works on how EQs sound, not on their settings.** It treats two EQs as
  similar when their response curves are close (weighted RMS difference, overall level
  ignored), so it can predict how much you'd like an EQ you haven't heard, and how sure
  it is. Answers are probit (Thurstone) comparisons, ties counting half a win each
  way. (Graded "slightly / clearly" answers were tried and didn't help: the extra
  resolution brought about as much noise as information.) The posterior is a Laplace approximation (Chu & Ghahramani
  2005), with hyperparameters chosen by evidence.
- **Each ranking holds the best EQ so far and the three most promising untried
  ones**, in random order: the highest predicted preference plus 2× its uncertainty,
  among variations of the best and of other good candidates and some broader samples.
  All four differ from each other by at least the smallest step (below). An A/B trial
  is the same with one challenger.
- **"Can't hear a difference"** (A/B) and **"They all sound the same"** (ranking) are
  ties, and they raise the app's difference threshold. EQs shown together always differ
  by at least 1.2× that threshold, the *smallest step* in the stats line. It starts at
  0.35 dB (a 0.42 dB step) and in practice only rises: telling two EQs apart would lower
  it only for a pair closer than the threshold, which is never shown. So it's a lower
  limit on step size, not a measurement of your hearing. Two alternatives were tried in
  simulation and rejected: letting ties in a ranking raise it too (it ran to its 2 dB
  limit, for sharp listeners as well) and keeping ranked EQs at least 0.8–1.2 dB apart
  (fine-tuning near the best needs small steps).
- **"No preference"** is a genuine tie. EQs that sound clearly different but are rated
  about as good as the best are offered as separate profiles at the end (up to three).
  In stage 1, about 30% of comparisons go to finding and developing such an
  alternative or comparing it directly with the best; later stages only keep refining
  alternatives that already exist (10%), so they don't slow down the main result. (cf. Harman's finding that listeners split into groups that prefer
  quite different targets.)
- **Songs.** The model splits your preference into a part shared by all songs and a
  per-song part: `g(EQ, song) = f(EQ) + h_song(EQ)`, each song's `h` independent of
  the others (a sum of two Gaussian-process kernels, one of them only between answers
  on the same song). How large the per-song part is gets learned from your answers;
  when songs don't matter, it goes to zero and the model is the plain one. The best
  EQ, the profiles and the export all use the shared part `f`. This is Toole's
  "circle of confusion": since recordings are mixed on different monitors and
  headphones, each needs a slightly different correction, and only what's common to
  them belongs in a fixed headphone EQ.
  In simulation, with a listener whose preferred bass and treble shelves move from
  song to song (standard deviation 1.5 and 2.5 dB, 5 songs), a Medium session ends at
  0.39 / 0.29 of flat's distance from what's best across all the songs (ideal with a
  dip / shelves-only ideal), against 0.51 / 0.39 when songs are ignored, where the
  search barely improves after its first 40 answers. When songs don't matter, the
  learned per-song part is zero and results are as without it.
- Every tenth or so trial repeats an earlier comparison on the same song, sides
  swapped, to measure how consistent your answers are. In ranking sessions it's an A/B
  trial between the best and worst of a recent ranking.
- **Listening time** is recorded with each answer for later analysis: seconds of
  actual listening (playing, not paused, scrubbing or loading), how often you switched
  between versions, and whether you changed songs, scrubbed or changed the volume while
  deciding. The model
  doesn't use it (yet): first, real sessions have to show whether quick answers really
  are more reliable than slow ones.
- **Early stopping.** Each comparison also estimates the chance that anything worth
  trying beats the best by a meaningful margin (preferred about 57% of the time). When
  that stays below 10% for 15 comparisons in a row (and at least 20 into the stage),
  the stage is done. It's deliberately cautious: in simulation it never cost quality,
  and ends sessions early mainly when what you like is simple (e.g. a shelves-only
  ideal: Medium sessions settled after 138 of 160 answers on average).
- **Pruning.** At the end, filters are removed one at a time while the model predicts
  that removing them costs almost nothing. Locked imported filters are never removed.
  In simulation this drops about one filter in ten at no measurable cost.

The search space grows in stages, so early comparisons only decide broad questions:

| Stage | Adjustable | Short | Medium | Long |
|---|---|---|---|---|
| 1. Tonal balance | Bass and treble shelf level and slope (Q), presence peak level | 80 | 60 | 50 |
| 2. Bands | + warmth, midrange, harshness and sibilance peaks (level, nearby frequency) | – | 100 | 90 |
| 3. Refinement | Frequencies and Qs unlocked; up to 3 narrow peaks can be added or removed | – | – | 100 |

Stage-1 levels reach ±9 dB for the shelves and ±7.5 dB for the presence peak: on
headphones far from your taste (say, much too bright and thin), narrower limits (±6 /
±5 dB) left the result pinned at the edge in simulation, and the wider ones cost nothing
for listeners who need less. Saved sessions pick up range changes when loaded.

A new stage starts with its new filters at 0 dB, so every EQ heard so far sounds the
same and the model carries over unchanged. Later stages keep re-adjusting earlier
filters too, so e.g. the bass level found first stays open to revision. Parameter
limits reflect rather than clamp, so values don't pile up at the edges.

The project started as a genetic algorithm ("Genetic EQ"). Against the simulated
listener below, the model-based search reaches the GA's final quality in a third or
less of the comparisons, and ends well ahead of it; the GA is in the git history.

Every candidate is **loudness matched** on the actual track: the gain is computed from
the track's long-term spectrum, weighted with BS.1770 K-weighting. All chains carry
8 dB of headroom, so boosts don't clip. Switching is a 20 ms fade out, then a 20 ms
fade in of the other EQ at the same playback position: a ~40 ms dip with no overlap,
as ITU-R BS.1116 recommends, so no click and no moment where both EQs blend. All EQs
of a trial run all the time, so there's no filter-state glitch.

### Ranking trials

A ranking of k EQs is turned into its k(k−1)/2 pairwise comparisons, each weighted
2/k: a ranking of 4 counts as 6 comparisons at half weight, i.e. three comparisons'
worth of evidence, and tied places count as ties. Only the order is used, never how
far apart you'd place them (BS.1534 analyses its scores the same way when listeners
use the scale differently). The three challengers are chosen like A/B challengers
(most promising first) but must sound at least a little different from each other,
and are shown in random order. Consistency checks stay A/B: a repeat of the best vs
worst of a recent ranking with a clear gap.

The hidden anchor is the trial's first EQ with a −15 dB high shelf at 3.5 kHz
(BS.1534's 3.5 kHz low anchor). It appears in a random quarter of ranking trials, so
it can't be predicted (BS.1116 § 2), replacing one challenger. A trial where it isn't
ranked last counts at half weight. Answers are never discarded for disagreeing with
the rest (BS.1116 § 3.2.2).

Against the simulated listener (24 runs each; quality is the remaining audible error,
lower is better), ranking sessions with half the trials against full A/B sessions:

| Ideal / listener / length | A/B, all trials | Ranking, 50% | Ranking, 50%, 1.5× noisier |
|---|---|---|---|
| Bassy, typical, Short | 0.34 | 0.34 | 0.35 |
| Bassy, typical, Medium | 0.25 | 0.21 | 0.29 |
| Bright, typical, Short | 0.14 | 0.12 | 0.13 |
| Bright, typical, Medium | 0.15 | 0.11 | 0.17 |
| Bassy, sharp, Short | 0.32 | 0.31 | |
| Bassy, sharp, Medium | 0.15 | 0.11 | |
| Bright, sharp, Short | 0.08 | 0.08 | |
| Bright, sharp, Medium | 0.07 | 0.07 | |

So half the trials as rankings is as good as A/B or better (in an 8-run sweep, a third
of the trials roughly matched A/B, and the full count was better still). The
simulation assumes judging one of four is as reliable as judging one of two: if it's
1.5× as noisy (last column), rankings at 50% fall slightly behind on Medium; at 2× they
lose clearly. A ranking also takes longer than an A/B answer (four to hear, not two),
so half the trials need not mean less time. Rankings are the default because each
answer is more deliberate: you pick the one you like most out of four, rather than
the lesser of two. The hidden anchor costs nothing measurable (without
it: 0.34, 0.19, 0.12, 0.12 for the typical rows). 3 EQs per trial did worse than 4 at
the same number of trials.

### BS.1116 and BS.1534

The trial design borrows from the two ITU-R standards for listening tests: BS.1116
(small impairments, double-blind triple-stimulus) and BS.1534 (MUSHRA, intermediate
quality, several versions rated at once). Taken from them: one question about
long-term listening rather than impressiveness, short looped excerpts, a ~40 ms dip
when switching, loudness matching, several versions per trial, a hidden low anchor
presented unpredictably, rank-only use of answers, consistency checks, breaks after
~20 minutes, a fixed listening level (changes noted), songs from several styles, and
keeping every answer. Not taken: MUSHRA's 0–100 slider scale (graded answers made
noisy listeners worse in simulation), the hidden reference (there's no known-correct
EQ to hide), and screening listeners out.

## System-wide EQ

The app finds and exports an EQ. To apply it system-wide, load the export into an
existing host: Equalizer APO or Peace (Windows), EasyEffects or CamillaDSP (Linux),
Wavelet (Android), or a macOS EQ app that accepts these formats. A built-in macOS
system-wide mode using Core Audio process taps (macOS 14.2+) is a planned follow-up.

## Development

```text
xtask/        `cargo app`: release build + macOS .app bundle (icon, Info.plist, signing)
crates/
  geq-core/   DSP (RBJ biquads), curves & loudness, EQ parametrisation & stages, the
              Gaussian-process preference model, the search session, importers and
              exporters. No audio I/O; fully unit-tested.
  geq-app/    eframe/egui UI, symphonia decoding, sinc resampling, cpal playback.
```

```bash
cargo test --release
```

`crates/geq-core/tests/fake_listener.rs` runs whole sessions against a simulated
listener with hidden ideal curves, a hearing threshold, an indifference band and
judgement noise. It's how the search was tuned. To see how close each session length
gets:

```bash
cargo test -p geq-core --release --test fake_listener -- --ignored --nocapture
```

Last measured (champion's distance from the ideal relative to flat, lower is better;
the "typical" listener is fairly noisy; 16 sessions each, ±0.03 between runs is noise):

| Length | Ideal with a dip: typical | sharp | Shelves-only ideal: typical | sharp | GA, ideal with a dip: typical | sharp |
|---|---|---|---|---|---|---|
| Short (80) | 0.34 | 0.32 | 0.15 | 0.07 | 0.44 | 0.40 |
| Medium (160) | 0.23 | 0.15 | 0.16 | 0.08 | 0.42 | 0.30 |
| Long (240) | 0.25 | 0.13 | 0.16 | 0.08 | 0.35 | 0.27 |
| Endless (400) | 0.24 | 0.12 | 0.16 | 0.07 | 0.35 | 0.23 |

Short sessions can't fix the 4.5 kHz dip in the first ideal (only stage 2 has the
filter for it), which is why a sharp listener gains a lot from Medium. When the
simulated listener judges by a different distance than the model uses, results are
similar: Short 0.26 / 0.20, Medium 0.21 / 0.13, Long 0.18 / 0.12 (ideal with a dip,
8 sessions each).

Starting from an imported EQ (simulated sharp-ish listener whose ideal includes a narrow
7 kHz dip that the imported EQ already fixes, Short session): from flat 0.43, the
imported EQ alone 0.59, refined from it 0.29, locked and built around 0.29 (the same,
since a Short session keeps imported filters fixed). A wrong +4 dB filter in an
imported EQ is mostly corrected: 0.45 → 0.19 over a Medium session.

With two very different ideals the listener likes equally, both are offered as profiles
at the end in about 1 in 6 Short sessions; with a single ideal, an extra profile is
almost never offered (1 in 16 sessions or fewer).
