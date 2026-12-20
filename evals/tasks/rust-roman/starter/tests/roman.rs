use roman::roman_to_int;
#[test] fn basic() { assert_eq!(roman_to_int("III"),3); assert_eq!(roman_to_int("LVIII"),58); }
#[test] fn subtractive() { assert_eq!(roman_to_int("IV"),4); assert_eq!(roman_to_int("IX"),9); assert_eq!(roman_to_int("MCMXCIV"),1994); }
