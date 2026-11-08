fn classify(x: i64) -> i64 {
    if x == 0 { 10 } else if x == 1 { 20 } else if x == 2 { 30 } else if x == 3 { 40 } else { 50 }
}
fn main() {
    let mut sum: i64 = 0;
    let mut i: i64 = 0;
    let mut m: i64 = 0;
    while i < 5_000_000 {
        sum += classify(m);
        m += 1;
        if m >= 5 { m = 0; }
        i += 1;
    }
    std::process::exit(sum as i32);
}
