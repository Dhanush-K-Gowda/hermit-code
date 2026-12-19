pub fn mean(xs: &[f64]) -> f64 { if xs.is_empty() { 0.0 } else { xs.iter().sum::<f64>() / xs.len() as f64 } }
pub fn variance(xs: &[f64]) -> f64 { if xs.is_empty() { return 0.0; } let m = mean(xs); xs.iter().map(|x| (x-m)*(x-m)).sum::<f64>() / xs.len() as f64 }
