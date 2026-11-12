fn main() {
    let mut sum: i64 = 0;
    for i in 0..10_000_000 { sum = sum + i * 3 - 7; }
    std::process::exit((sum % 1000) as i32);
}