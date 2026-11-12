fn main() {
    let mut a = [0i64; 1000];
    for i in 0..1000 { a[i] = (i as i64 * 7919) % 1000; }
    for i in 0..1000 {
        for j in 0..(999 - i) {
            if a[j] > a[j + 1] { a.swap(j, j + 1); }
        }
    }
    std::process::exit((a[500] % 256) as i32);
}