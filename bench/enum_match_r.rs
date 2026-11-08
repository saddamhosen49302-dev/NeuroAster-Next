enum State { Start, Running(i64), Done }
fn step(s: State) -> State {
    match s {
        State::Start => State::Running(0),
        State::Running(n) => State::Running(n + 1),
        State::Done => State::Done,
    }
}
fn main() {
    let mut s = State::Start;
    let mut i: i64 = 0;
    while i < 1_000_000 { s = step(s); i += 1; }
    std::process::exit(0);
}
