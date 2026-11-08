fn deep(n: i64) -> i64 { if n == 0 { 0 } else { 1 + deep(n-1) } }
fn main() {
    let mut sum: i64 = 0;
    let mut i: i64 = 0;
    while i < 1000 { sum += deep(1000); i += 1; }
    std::process::exit(sum as i32);
}
