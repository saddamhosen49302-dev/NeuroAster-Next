fn main() {
    let mut x = true;
    let mut y = false;
    let mut i: i64 = 0;
    while i < 10_000_000 {
        x = !y && x;
        y = y || !x;
        i += 1;
    }
    std::process::exit(if x { 1 } else { 0 });
}
