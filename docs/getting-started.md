# Getting Started with NeuroAster

This guide walks you from zero to a working NeuroAster program in 5 minutes.

## Prerequisites

- **Rust toolchain** (stable) - builds the compiler
- **GCC** - links the generated C code
- **PowerShell** (Windows) or bash (Linux/macOS)

Verify:

```
cargo --version
gcc --version
```

## Step 1: Build the compiler

From the repository root:

```
cargo build --release -p asterc
```

This produces `target\release\asterc.exe` (or `asterc` on Unix).

## Step 2: Write your first program

Create `hello.ast`:

```rust
fn main() -> int {
    return 42;
}
```

The `main` function returns `int` (64-bit signed integer). The return value
becomes the process exit code.

## Step 3: Compile and run

```
target\release\asterc.exe hello.ast -o hello.c
gcc hello.c -o hello.exe
.\hello.exe
echo $LASTEXITCODE
```

Expected output: `42`.

## Step 4: Try a real example

From `examples/cookbook/`, pick any file. For example, `02_functions.ast`:

```rust
fn add(a: int, b: int) -> int {
    return a + b;
}

fn main() -> int {
    return add(3, 4);
}
```

Compile and run - exit code will be `7`.

## Next steps

- Read `language-reference.md` for the full syntax
- Browse `examples/cookbook/` for feature-by-feature samples
- Every cookbook file is verified end-to-end

## Troubleshooting

| Symptom | Fix |
|---------|-----|
| `cannot find asterc` | Run `cargo build --release -p asterc` from repo root |
| `gcc: not found` | Install GCC (MinGW on Windows, `build-essential` on Linux) |
| Type errors from `asterc` | Check the caret `^` in the error - it points at the problem |
| Segfault at runtime | Open a bug with the smallest `.ast` that reproduces |
