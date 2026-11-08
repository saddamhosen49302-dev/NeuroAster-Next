fn main() {
    let mut total: i64 = 0; let mut outer: i64 = 0;
    while outer < 1000 {
        let mut inner: i64 = 0;
        while inner < 1000 {
            if inner >= 500 { break; }
            total += 1;
            inner += 1;
        }
        outer += 1;
    }
    std::process::exit(total as i32);
}
