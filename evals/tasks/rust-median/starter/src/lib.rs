pub fn median(xs: &[f64]) -> f64 {
    if xs.is_empty() { return 0.0; }
    xs[xs.len() / 2]
}
