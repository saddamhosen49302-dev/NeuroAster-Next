fn main() {
    let mut i: i64 = 0;
    while i < 100_000 {
        let s = String::from("hello world!");
        drop(s);
        i += 1;
    }
    std::process::exit(i as i32);
}
