fn classify(x: i64) -> i64 {
    if x < 0 { -1 } else if x == 0 { 0 } else if x < 10 { 1 } else if x < 100 { 2 } else { 3 }
}
fn main() {
    let mut sum: i64 = 0;
    let mut i: i64 = 0;
    while i < 5_000_000 {
        sum += classify(i % 200);
        i += 1;
    }
    std::process::exit(sum as i32);
}
