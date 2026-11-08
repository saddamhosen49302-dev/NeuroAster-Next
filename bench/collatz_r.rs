fn collatz_len(n: i64) -> i64 {
    let mut x = n; let mut len: i64 = 0;
    while x != 1 { if x % 2 == 0 { x /= 2; } else { x = 3 * x + 1; } len += 1; }
    len
}
fn main() {
    let mut max_len: i64 = 0; let mut i: i64 = 1;
    while i < 10000 { let l = collatz_len(i); if l > max_len { max_len = l; } i += 1; }
    std::process::exit(max_len as i32);
}
