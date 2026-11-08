fn mod_pow(base: i64, exp: i64, m: i64) -> i64 {
    let mut result: i64 = 1;
    let mut b = base % m;
    let mut e = exp;
    while e > 0 {
        if e % 2 == 1 { result = (result * b) % m; }
        b = (b * b) % m;
        e /= 2;
    }
    result
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 1;
    while i < 500_000 { sum += mod_pow(i, 12345, 1000007); i += 1; }
    std::process::exit((sum % 1000) as i32);
}
