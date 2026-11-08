fn main() {
    let mut b = true; let mut count: i64 = 0; let mut i: i64 = 0;
    while i < 5_000_000 { b = !b; if b { count += 1; } i += 1; }
    std::process::exit(count as i32);
}
