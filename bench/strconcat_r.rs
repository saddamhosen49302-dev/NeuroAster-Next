fn main() {
    let mut s = String::from("start");
    let mut i: i64 = 0;
    while i < 10_000 {
        s.push('x');
        i += 1;
    }
    std::process::exit(0);
}
