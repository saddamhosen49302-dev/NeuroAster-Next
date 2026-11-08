#[inline]
fn sum8(a: i64, b: i64, c: i64, d: i64, e: i64, f: i64, g: i64, h: i64) -> i64 {
    a + b + c + d + e + f + g + h
}
fn main() {
    let mut sum: i64 = 0;
    let mut i: i64 = 0;
    while i < 5_000_000 {
        sum += sum8(i, i+1, i+2, i+3, i+4, i+5, i+6, i+7);
        i += 1;
    }
    std::process::exit(sum as i32);
}
