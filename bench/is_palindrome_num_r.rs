fn is_pal(n: i64) -> i64 {
    let mut x = n; let mut r: i64 = 0;
    while x > 0 { r = r * 10 + (x % 10); x /= 10; }
    if r == n { 1 } else { 0 }
}
fn main() {
    let mut count: i64 = 0; let mut i: i64 = 1;
    while i < 1_000_000 { count += is_pal(i); i += 1; }
    std::process::exit(count as i32);
}
