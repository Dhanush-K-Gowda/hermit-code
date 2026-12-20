pub fn average(xs: &[f64]) -> f64 { if xs.is_empty() { 0.0 } else { xs.iter().sum::<f64>() / xs.len() as f64 } }
pub fn variance(_xs: &[f64]) -> f64 { 0.0 }
