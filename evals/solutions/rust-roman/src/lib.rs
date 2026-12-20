pub fn roman_to_int(s: &str) -> i32 {
    let val = |c: char| match c { 'I'=>1,'V'=>5,'X'=>10,'L'=>50,'C'=>100,'D'=>500,'M'=>1000,_=>0 };
    let chars: Vec<char> = s.chars().collect();
    let mut total = 0;
    for i in 0..chars.len() {
        let v = val(chars[i]);
        if i + 1 < chars.len() && val(chars[i+1]) > v { total -= v; } else { total += v; }
    }
    total
}
