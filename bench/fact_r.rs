fn fact(n: i64) -> i64 { if n <= 1 { 1 } else { n * fact(n-1) } }
fn main() {
    let mut sum: i64 = 0;
    let mut i: i64 = 0;
    while i < 100_000 { sum += fact(20); i += 1; }
    std::process::exit(0);
}
