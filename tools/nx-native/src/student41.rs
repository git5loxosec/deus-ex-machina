// Cheap features available after E5/BETO, before either heavyweight vote.
pub fn features(v: &[f32]) -> [f64; 11] {
    let at = |i: usize| f64::from(v[i]);
    [
        1.,
        (at(0) - 0.92) * 16.,
        at(1) / 4.,
        at(2) / 4.,
        at(3) * 2. - 1.,
        at(4) - 0.8,
        at(5) / 16. - 1.,
        at(6),
        at(11) * 4.,
        at(16),
        at(19) / 8.,
    ]
    .map(|x| x.clamp(-3., 3.))
}
pub fn dot(x: &[f64; 11], w: &[f64; 11]) -> f64 {
    x.iter().zip(w).map(|(a, b)| a * b).sum()
}
pub fn sigmoid(z: f64) -> f64 {
    1. / (1. + (-z).exp())
}
