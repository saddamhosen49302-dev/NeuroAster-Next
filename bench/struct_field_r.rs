struct Point { x: i64, y: i64, z: i64 }
fn main() {
    let mut p = Point { x: 0, y: 0, z: 0 };
    let mut i: i64 = 0;
    while i < 5_000_000 {
        p.x += 1;
        p.y += p.x;
        p.z += p.y;
        i += 1;
    }
    std::process::exit((p.x + p.y + p.z) as i32);
}
