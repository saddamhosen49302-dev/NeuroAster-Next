# NeuroAster Language Reference

Compact reference of verified syntax. Everything on this page is tested by
the cookbook or the 428-test suite.

## Program structure

A program is a sequence of top-level items: `fn`, `struct`, `enum`, `trait`,
`impl`, `mod` (not yet). Exactly one `fn main() -> int` is required for
executable targets.

## Types

| Type       | Notes |
|------------|-------|
| `int`      | 64-bit signed |
| `float`    | 64-bit IEEE-754 |
| `bool`     | `true` / `false` |
| `char`     | Single codepoint |
| `string`   | UTF-8, auto-freed (RAII) |
| `()`       | Unit - implicit when a function has no return type |
| `[T]`      | Slice/array |
| `*T`       | Raw pointer |
| `&T`       | Reference (with optional lifetime `&'a T`) |
| `fn(A) -> B` | Function pointer |

## Variables

```rust
let x = 5;              // inferred int
let y: int = 10;        // explicit
let mut counter = 0;    // mutable
counter = counter + 1;
```

## Functions

```rust
fn add(a: int, b: int) -> int {
    return a + b;       // explicit return
}

fn double(x: int) -> int {
    x * 2               // or tail expression
}
```

## Control flow

```rust
if cond { ... } else { ... }

while cond {
    ...
}

match value {
    0 => { ... },
    1 => { ... },
    _ => { ... },
}
```

## Structs

```rust
struct Point {
    x: int,
    y: int,
}

let p = Point { x: 3, y: 4 };
p.x;    // field access
```

## Impl blocks (inherent methods)

```rust
impl Point {
    fn sum(self) -> int {
        return self.x + self.y;
    }
}

p.sum();
```

## Traits

```rust
trait Show {
    fn show(self) -> int;
}

impl Show for Point {
    fn show(self) -> int { return self.x; }
}

impl Show for int {   // primitives can implement traits
    fn show(self) -> int { return self; }
}
```

## Generics

### Generic functions

```rust
fn id<T>(x: T) -> T { x }
fn add<T>(x: T, y: T) -> T { x + y }
```

### Trait bounds

```rust
fn show_val<T: Show>(x: T) -> int {
    return x.show();
}
```

Missing impl is a compile-time error:

```
error: type `int` does not implement trait `Show` (required by `f`)
```

### Generic structs

```rust
struct Pair<T> { a: T, b: T }

let p: Pair<int> = Pair { a: 1, b: 2 };
let q: Pair<bool> = Pair { a: true, b: false };
```

Each concrete `T` produces a specialized struct (`Pair_int`, `Pair_bool`).

## Enums + pattern matching

```rust
enum Shape {
    Circle(int),
    Square(int),
}

match s {
    Shape::Circle(r) => { ... },
    Shape::Square(s) => { ... },
}
```

## Compilation targets

```
asterc file.ast --target host     -o file.c    # C
asterc file.ast --target wasm     -o file.wat  # WebAssembly
asterc file.ast --target avr      -o file.S    # AVR assembly
asterc file.ast --target plc-st   -o file.st   # PLC Structured Text
asterc file.ast --target verilog  -o file.v    # Verilog
```

## Semantic guarantees

- Undefined names: compile error + "did you mean?"
- Trait-bound violations: compile error + "add impl" hint
- Type mismatches: compile error + "check declared vs value" hint
- Field on non-struct: compile error + "method call?" hint

## Not yet supported

- Multi-file modules (`mod foo;`)
- Closures
- `async` / `await`
- Full Polonius-level borrow checker (partial NLL today)
- Multiple generic parameters (`<A, B>`)
