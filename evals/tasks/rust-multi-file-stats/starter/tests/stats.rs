use stats::summarize;
#[test] fn summary() { let (m,v) = summarize(&[2.0,4.0,4.0,4.0,5.0,5.0,7.0,9.0]); assert_eq!(m,5.0); assert_eq!(v,4.0); }
#[test] fn empty() { assert_eq!(summarize(&[]),(0.0,0.0)); }
