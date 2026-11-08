fn main() {
    let mut weighted: i64 = 0; let mut total: i64 = 0; let mut i: i64 = 0;
    while i < 5_000_000 { weighted += i * 3; total += 3; i += 1; }
    std::process::exit((weighted / total) as i32);
}
