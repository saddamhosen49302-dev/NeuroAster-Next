fn classify(x: i64) -> i64 {
    match x {
        0 if x == 0 => 10,
        _ if x > 100 => 20,
        _ => 30,
    }
}
fn main() {
    let mut sum: i64 = 0;
    let mut i: i64 = 0;
    while i < 5_000_000 { sum += classify(i % 200); i += 1; }
    std::process::exit(sum as i32);
}
