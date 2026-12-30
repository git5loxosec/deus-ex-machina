//! Small fitted trees compiled into the binary. Scores are margins relative
//! to the development cutoff. A malformed model cannot authorize a verdict.
use std::sync::OnceLock;
type Node = (i16, f64, i16, i16, f64);
type Model = (f64, f64, Vec<Vec<Node>>);
fn model(full: bool) -> Option<&'static Model> {
    static FAST: OnceLock<Option<Model>> = OnceLock::new();
    static FULL: OnceLock<Option<Model>> = OnceLock::new();
    let slot = if full { &FULL } else { &FAST };
    slot.get_or_init(|| {
        serde_json::from_str(if full {
            include_str!("pair28_full.json")
        } else {
            include_str!("pair28_fast.json")
        })
        .ok()
    })
    .as_ref()
}
pub(crate) fn margin(features: &[f32], full: bool) -> Option<f64> {
    if features.len() != if full { 24 } else { 20 } || features.iter().any(|x| !x.is_finite()) {
        return None;
    }
    predict(features, model(full)?)
}

// A distinct threshold calibrated on news and descriptions. The input has no
// identities, dataset tags or sample IDs. Leave short, highly overlapping,
// role-sensitive pairs on the original route.
pub(crate) fn narrative(features: &[f32; 20]) -> Option<f64> {
    if !features.iter().all(|x| x.is_finite())
        || features[5] < 12.0
        || features[5] + features[19] < 24.0
        || features[3] >= 0.55
        || features[16] != 0.0
        || features[11] > 0.18
    {
        return None;
    }
    static MODEL: OnceLock<Option<Model>> = OnceLock::new();
    let m = MODEL
        .get_or_init(|| serde_json::from_str(include_str!("narrative30.json")).ok())
        .as_ref()?;
    predict(features, m)
}
fn predict(features: &[f32], (threshold, prior, trees): &Model) -> Option<f64> {
    if trees.len() != 112 {
        return None;
    }
    let mut z = *prior;
    for tree in trees {
        let mut i = 0usize;
        let mut leaf = None;
        for _ in 0..=3 {
            let &(f, split, left, right, value) = tree.get(i)?;
            if f == -2 {
                leaf = Some(value);
                break;
            }
            let x = f64::from(*features.get(usize::try_from(f).ok()?)?);
            i = usize::try_from(if x <= split { left } else { right }).ok()?;
        }
        z += leaf?;
    }
    let result = z - threshold;
    result.is_finite().then_some(result)
}
// Bound the full ensemble without the multilingual scores. Follow both
// branches for each missing feature. Independent extrema per tree may
// overestimate the interval, never narrow it. Only skip work outside both
// the translation band and the Studio polarity-review boundary.
pub(crate) fn bounds(v: &[f32; 20], small: [f32; 2]) -> Option<(f64, f64)> {
    interval41(v,Some(small))
}
pub(crate) fn interval41(v:&[f32;20],small:Option<[f32;2]>)->Option<(f64,f64)>{
    fn walk(t: &[Node], i: i16, x: &[f32], depth: u8) -> Option<(f64, f64)> {
        let &(f, cut, l, r, val) = t.get(usize::try_from(i).ok()?)?;
        if f == -2 {
            return val.is_finite().then_some((val, val));
        }
        if depth == 3 || !(0..24).contains(&f) || !cut.is_finite() {
            return None;
        }
        if f == 20 || f == 21 || f as usize >= x.len() {
            let a = walk(t, l, x, depth + 1)?;
            let b = walk(t, r, x, depth + 1)?;
            return Some((a.0.min(b.0), a.1.max(b.1)));
        }
        walk(
            t,
            if f64::from(x[f as usize]) <= cut {
                l
            } else {
                r
            },
            x,
            depth + 1,
        )
    }
    let x = match small {Some(s)=>crate::align28::extend(v.to_vec(), &[[0.; 2], s]),None=>v.to_vec()};
    let (cut, prior, trees) = model(true)?;
    if trees.len() != 112 || !x.iter().all(|f| f.is_finite()) {
        return None;
    }
    let (mut lo, mut hi) = (*prior, *prior);
    for tree in trees {
        let (a, b) = walk(tree, 0, &x, 0)?;
        lo += a;
        hi += b;
    }
    Some((lo - cut, hi - cut))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exported_parameters_match_development_rows() {
        for (full, fixtures) in [
            (false, include_str!("fixtures28_fast.json")),
            (true, include_str!("fixtures28_full.json")),
        ] {
            let rows: Vec<(Vec<f32>, f64)> = serde_json::from_str(fixtures).unwrap();
            assert_eq!(rows.len(), 8);
            for (f, m) in rows {
                assert!((margin(&f, full).unwrap() - m).abs() < 1e-7);
            }
        }
    }
    #[test]
    fn interval_always_contains_full_result() {
        let fixtures: Vec<(Vec<f32>, f64)> =
            serde_json::from_str(include_str!("fixtures28_full.json")).unwrap();
        for (mut x, _) in fixtures {
            let small = [x[22] + x[23] * 0.5, x[22] - x[23] * 0.5];
            let f = x[..20].try_into().unwrap();
            let (lo, hi) = bounds(&f, small).unwrap();
            x[22] = (small[0] + small[1]) * 0.5;
            x[23] = (small[0] - small[1]).abs();
            for m in -24..25 {
                for diff in 0..21 {
                    x[20] = m as f32 * 0.25;
                    x[21] = diff as f32 * 0.5;
                    let z = margin(&x, true).unwrap();
                    assert!(lo <= z && z <= hi);
                }
            }
        }
        assert!(bounds(&[0.; 20], [f32::NAN, 0.]).is_none());
    }
    #[test]
    fn reject_bad_input() {
        assert!(margin(&[f32::NAN; 20], false).is_none());
        assert!(margin(&[0.; 20], true).is_none());
        assert!(margin(&[0.; 24], false).is_none());
    }
}

#[cfg(test)]
mod news_tests {
    #[test]
    fn preserve_ambiguous_roles_numbers_and_short_utterances() {
        let mut x = [0f32; 20];
        x[5] = 12.;
        x[19] = 14.;
        x[3] = 0.42;
        assert!(super::narrative(&x).is_some_and(|v| v.is_finite()));
        for (k, bad) in [
            (3, 0.55),
            (19, 0.),
            (5, 10.),
            (16, 1.),
            (11, 0.23),
            (0, f32::NAN),
        ] {
            let mut row = x;
            row[k] = bad;
            assert!(super::narrative(&row).is_none());
        }
    }
}
