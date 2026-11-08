trait Show { fn show(self) -> i64; }
impl Show for i64 { fn show(self) -> i64 { self } }
fn main() {
    let mut sum: i64 = 0;
    let mut i: i64 = 0;
    while i < 5_000_000 { sum += i.show(); i += 1; }
    std::process::exit(sum as i32);
}
