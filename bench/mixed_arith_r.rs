fn main() {
    let mut x: i64 = 100;
    let mut i: i64 = 0;
    while i < 5_000_000 {
        x = x + 7;
        x = x - 3;
        x = x * 2;
        x = x / 4;
        x = x % 1000;
        i += 1;
    }
    std::process::exit(x as i32);
}
