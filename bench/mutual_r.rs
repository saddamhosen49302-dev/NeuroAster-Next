fn is_even(n: i64) -> bool { if n == 0 { true } else { is_odd(n-1) } }
fn is_odd(n: i64) -> bool { if n == 0 { false } else { is_even(n-1) } }
fn main() {
    let mut count: i64 = 0;
    let mut i: i64 = 0;
    while i < 100_000 { if is_even(100) { count += 1; } i += 1; }
    std::process::exit(count as i32);
}
