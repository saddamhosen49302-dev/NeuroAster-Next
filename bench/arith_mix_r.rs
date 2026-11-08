fn main() {
    let mut x: i64 = 0;
    let mut i: i64 = 0;
    while i < 10_000_000 {
        x = x + i;
        x = x - (i / 2);
        x = x * 2;
        x = x / 2;
        i += 1;
    }
    std::process::exit(x as i32);
}
