pub mod stats;
pub fn summarize(xs: &[f64]) -> (f64, f64) { (stats::mean(xs), stats::variance(xs)) }
