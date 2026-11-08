struct Inner { a: i64, b: i64 }
struct Outer { i1: Inner, i2: Inner }
fn main() {
    let mut o = Outer { i1: Inner { a: 0, b: 0 }, i2: Inner { a: 0, b: 0 } };
    let mut n: i64 = 0;
    while n < 5_000_000 { o.i1.a += 1; o.i2.b += 1; n += 1; }
    std::process::exit((o.i1.a + o.i2.b) as i32);
}
