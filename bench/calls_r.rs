#[inline(always)]
fn add1(x: i64) -> i64 { x + 1 }
fn main() {
    let mut sum: i64 = 0;
    let mut i: i64 = 0;
    while i < 10_000_000 { sum = add1(sum); i += 1; }
    std::process::exit(sum as i32);
}
