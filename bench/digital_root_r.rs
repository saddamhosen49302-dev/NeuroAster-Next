fn root(n: i64) -> i64 {
    let mut x = n;
    while x >= 10 {
        let mut s: i64 = 0;
        while x > 0 { s += x % 10; x /= 10; }
        x = s;
    }
    x
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 1;
    while i < 500_000 { sum += root(i); i += 1; }
    std::process::exit(sum as i32);
}
