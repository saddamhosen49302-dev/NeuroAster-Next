fn is_perfect(n: i64) -> i64 {
    let mut s: i64 = 0; let mut d: i64 = 1;
    while d < n { if n % d == 0 { s += d; } d += 1; }
    if s == n { 1 } else { 0 }
}
fn main() {
    let mut count: i64 = 0; let mut i: i64 = 2;
    while i < 10000 { count += is_perfect(i); i += 1; }
    std::process::exit(count as i32);
}
