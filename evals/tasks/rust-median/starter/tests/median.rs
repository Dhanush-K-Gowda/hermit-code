use median::median;
#[test] fn odd() { assert_eq!(median(&[3.0,1.0,2.0]), 2.0); }
#[test] fn even() { assert_eq!(median(&[4.0,1.0,3.0,2.0]), 2.5); }
#[test] fn empty() { assert_eq!(median(&[]), 0.0); }
#[test] fn single() { assert_eq!(median(&[7.0]), 7.0); }
