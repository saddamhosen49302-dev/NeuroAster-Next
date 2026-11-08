fn search(target: i64, size: i64) -> i64 {
    let mut lo: i64 = 0;
    let mut hi: i64 = size - 1;
    while lo <= hi {
        let mid = (lo + hi) / 2;
        if mid == target { return mid; }
        if mid < target { lo = mid + 1; } else { hi = mid - 1; }
    }
    -1
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 0;
    while i < 1_000_000 { sum += search(i % 1000, 1000); i += 1; }
    std::process::exit(sum as i32);
}
