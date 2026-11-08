#[derive(Default)]
struct P { x: i64, y: i64 }
fn main() {
    let mut p = P::default();
    let mut i: i64 = 0;
    while i < 5_000_000 { p.x += 1; p.y += 2; i += 1; }
    std::process::exit((p.x + p.y) as i32);
}
