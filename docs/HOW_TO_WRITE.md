# How to Write NeuroAster-Next (`aster`) Code

This guide shows **how to write** programs in `aster`—including syntax rules, bilingual keywords (English & Bangla), and how to compile them.

## 1. Basic Program Structure
An executable program starts with `main` returning an `int` (64-bit signed integer):
```rust
fn add(a: int, b: int) -> int {
    return a + b;
}

fn main() -> int {
    let x = 10;
    let mut y = 20;
    y = add(x, y);
    return y;
}
```

## 2. Bilingual Syntax Concept (English & Bangla)
NeuroAster supports dual-keyword syntax in English and বাংলা (`বাংলা`) so developers and learners can write code naturally in their preferred script/language while targeting the same compiler pipeline.

## 3. Data Types & Variables
- **Immutable by default:** `let count = 5;`
- **Mutable:** `let mut total = 0;`
- **Common types:** `int`, `float`, `bool`, `char`, `string`, `[T]`, `*T`, `&'a T`, `Tensor`, `NeuralModule`.

## 4. Control Flow (`if`, `while`, `match`)
```rust
fn classify(n: int) -> int {
    if n > 10 {
        return 1;
    } else {
        return 0;
    }
}
```

## 5. Compiling Your `.ast` File
```powershell
cd C:\Users\hp\NeuroAster-Next
cargo build --release -p asterc
target\release\asterc.exe my_program.ast --target host -o my_program.c
gcc my_program.c -o my_program.exe
.\my_program.exe
```

See also:
- [Getting Started](./getting-started.md)
- [Language Reference](./language-reference.md)
- [Documentation Index](./README.md)
