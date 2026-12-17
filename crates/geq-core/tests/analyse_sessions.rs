//! Reliability analysis of saved sessions (run by hand):
//! GEQ_SESSIONS=a.json,b.json cargo test --release --test analyse_sessions -- --ignored --nocapture
use geq_core::curve::perceptual_distance;
use geq_core::search::{Answer, Item, Session};
use serde_json::Value;

fn phi(z: f64) -> f64 {
    // Abramowitz–Stegun 7.1.26 via erf.
    let x = z / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.3275911 * x.abs());
    let y = 1.0 - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * (-x * x).exp();
    0.5 * (1.0 + if x >= 0.0 { y } else { -y })
}

/// (candidate, rank) of a record's candidates (0 = best), anchor excluded.
fn placed(s: &Session, i: usize) -> Vec<(usize, i64)> {
    let r = &s.records()[i];
    if let Some(a) = r.answer {
        return match a {
            Answer::PreferA => vec![(r.trial.a, 0), (r.trial.b, 1)],
            Answer::PreferB => vec![(r.trial.a, 1), (r.trial.b, 0)],
            _ => vec![(r.trial.a, 0), (r.trial.b, 0)],
        };
    }
    let ranks = r.ranks.as_ref().unwrap();
    r.trial
        .items()
        .iter()
        .zip(ranks)
        .filter_map(|(it, &k)| match it {
            Item::Candidate(c) => Some((*c, k as i64)),
            Item::Anchor => None,
        })
        .collect()
}

fn with_records(v: &Value, keep: &dyn Fn(usize) -> bool, truncate_candidates: Option<usize>) -> Session {
    let mut v = v.clone();
    let recs: Vec<Value> = v["records"].as_array().unwrap().iter().enumerate().filter(|(i, _)| keep(*i)).map(|(_, r)| r.clone()).collect();
    v["records"] = Value::Array(recs);
    v["pending"] = Value::Null;
    if let Some(n) = truncate_candidates {
        let c: Vec<Value> = v["candidates"].as_array().unwrap()[..n].to_vec();
        v["candidates"] = Value::Array(c);
    }
    Session::from_json(&v.to_string()).unwrap()
}

#[test]
#[ignore]
fn analyse() {
    for path in std::env::var("GEQ_SESSIONS").unwrap().split(',') {
        let text = std::fs::read_to_string(path).unwrap();
        let mut v: Value = serde_json::from_str(&text).unwrap();
        if std::env::var("GEQ_NO_SONGS").is_ok() {
            v["config"]["per_song"] = Value::Bool(false);
        }
        let text = v.to_string();
        let full = Session::from_json(&text).unwrap();
        let m = full.records().len();
        let p = full.progress();
        let (sf, ell, rho) = full.model_scales();
        println!("\n=== {path}");
        println!(
            "{m} answers, {} candidates, threshold {:.2} dB, consistency {:?}, anchors {:?}, songs {}",
            full.candidate_count(),
            p.jnd_db,
            p.consistency,
            p.anchors,
            p.songs
        );
        println!(
            "model: sigma_f {sf}, length {ell} dB, per-song ratio {:.2}, slip (lapse) rate {:.2}",
            if p.songs > 1 { rho } else { 0.0 },
            full.lapse()
        );

        // Leave-one-out: fit on all other answers, predict this one (shared preference).
        let (mut n_pairs, mut correct, mut ll, mut n_adj, mut adj_ok, mut dist_sum) = (0usize, 0usize, 0.0, 0usize, 0usize, 0.0);
        let (mut n_top, mut top_ok, mut top_chance) = (0usize, 0.0, 0.0);
        let (mut ties, mut tie_pairs) = (0usize, 0usize);
        let mut by_dist: Vec<(f64, bool)> = vec![];
        for i in 0..m {
            let pl = placed(&full, i);
            if pl.len() < 2 {
                continue;
            }
            let loo = with_records(&v, &|j| j != i, None);
            let mu = |c: usize| loo.rating(c);
            let sd = |c: usize| loo.rating_sd(c);
            let mut levels: Vec<i64> = pl.iter().map(|x| x.1).collect();
            levels.sort();
            levels.dedup();
            for x in 0..pl.len() {
                for y in x + 1..pl.len() {
                    let (cx, rx) = pl[x];
                    let (cy, ry) = pl[y];
                    if rx == ry {
                        tie_pairs += 1;
                        continue;
                    }
                    let (w, l) = if rx < ry { (cx, cy) } else { (cy, cx) };
                    let d = mu(w) - mu(l);
                    n_pairs += 1;
                    correct += (d > 0.0) as usize;
                    ll += phi(d / (2.0 + sd(w).powi(2) + sd(l).powi(2)).sqrt()).max(1e-9).ln();
                    let dd = perceptual_distance(&full.candidate(w).curve, &full.candidate(l).curve);
                    dist_sum += dd;
                    by_dist.push((dd, d > 0.0));
                    let lw = levels.iter().position(|&k| k == rx.min(ry)).unwrap();
                    let lo = levels.iter().position(|&k| k == rx.max(ry)).unwrap();
                    if lo == lw + 1 {
                        n_adj += 1;
                        adj_ok += (d > 0.0) as usize;
                    }
                }
            }
            if levels.len() > 1 {
                // Was the model's favourite among the ones placed first?
                let fav = pl.iter().max_by(|a, b| mu(a.0).total_cmp(&mu(b.0))).unwrap();
                let firsts = pl.iter().filter(|x| x.1 == levels[0]).count();
                n_top += 1;
                top_ok += (fav.1 == levels[0]) as usize as f64;
                top_chance += firsts as f64 / pl.len() as f64;
            } else {
                ties += 1;
            }
        }
        println!(
            "held-out pairs: {correct}/{n_pairs} predicted ({:.0}%), mean log-likelihood {:.3} (chance -0.693), mean distance {:.2} dB",
            100.0 * correct as f64 / n_pairs as f64,
            ll / n_pairs as f64,
            dist_sum / n_pairs as f64
        );
        for (lo, hi) in [(0.0, 0.6), (0.6, 1.0), (1.0, 1.5), (1.5, 99.0)] {
            let b: Vec<&(f64, bool)> = by_dist.iter().filter(|x| x.0 >= lo && x.0 < hi).collect();
            if !b.is_empty() {
                let ok = b.iter().filter(|x| x.1).count();
                println!("  pairs {lo:.1}-{hi:.1} dB apart: {ok}/{} ({:.0}%)", b.len(), 100.0 * ok as f64 / b.len() as f64);
            }
        }
        println!("  adjacent places only: {adj_ok}/{n_adj} ({:.0}%)", 100.0 * adj_ok as f64 / n_adj.max(1) as f64);
        println!(
            "  favourite predicted: {:.0}/{n_top} ({:.0}%, chance {:.0}%); tied pairs {tie_pairs}, all-tied trials {ties}",
            top_ok,
            100.0 * top_ok / n_top as f64,
            100.0 * top_chance / n_top as f64
        );

        // Leader over time (each prefix with only the candidates heard by then).
        let max_id = |n: usize| {
            full.records()[..n].iter().flat_map(|r| r.trial.candidates()).max().unwrap_or(0) + 1
        };
        let final_leader = full.leaders()[0].id;
        let fc = full.candidate(final_leader).curve.clone();
        let mut prev: Option<Vec<f64>> = None;
        let step = if m > 60 { 10 } else { 5 };
        let mut ns: Vec<usize> = (1..=m / step).map(|k| k * step).collect();
        if ns.last() != Some(&m) {
            ns.push(m);
        }
        for n in ns {
            let s = with_records(&v, &|j| j < n, Some(max_id(n)));
            let l = s.leaders()[0];
            let c = full.candidate(l.id).curve.clone();
            let moved = prev.as_ref().map_or(String::from("   -"), |p| format!("{:.2}", perceptual_distance(p, &c)));
            let f = full.candidate(l.id).genome.active_filters();
            let desc: Vec<String> = f.iter().map(|x| format!("{:?}@{:.0} {:+.1}", x.kind, x.freq, x.gain_db)).collect();
            println!(
                "  after {n:3}: leader {:3} moved {moved} dB, from final {:.2} dB, sd {:.2}  [{}]",
                l.id,
                perceptual_distance(&c, &fc),
                l.sd,
                desc.join(", ")
            );
            prev = Some(c);
        }
        let (g, removed) = full.pruned(final_leader);
        println!("final leader (pruned {removed}):");
        for f in g.active_filters() {
            println!("   {:?} {:.0} Hz {:+.1} dB Q {:.2}", f.kind, f.freq, f.gain_db, f.q);
        }
    }
}
