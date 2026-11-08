struct Counter { n: i64 }
impl Counter {
    fn inc(&mut self) -> i64 { self.n += 1; self.n }
    fn get(&self) -> i64 { self.n }
}
fn main() {
    let mut c = Counter { n: 0 };
    let mut i: i64 = 0;
    while i < 1_000_000 { c.inc(); i += 1; }
    std::process::exit(c.get() as i32);
}
