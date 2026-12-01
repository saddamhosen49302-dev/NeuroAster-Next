use aster_compiler::codegen::{emit_c, emit_llvm, emit_wasm, specialize_generic_fns};
use aster_compiler::parser::parse_source;
use aster_compiler::sema;
use criterion::{black_box, criterion_group, criterion_main, Criterion, Throughput};

const BENCH_SRC: &str = r#"
struct Accumulator {
    total: int,
    count: int,
}

fn apply_cap<F: for<'a> Fn(&'a int) -> int>(f: F, v: int) -> int {
    return f(&v);
}

fn repeat_apply<F: for<'a> FnMut(&'a int) -> int>(f: F, n: int) -> int {
    let mut i = 0;
    let mut last = 0;
    while i < n {
        last = f(&i);
        i = i + 1;
    }
    return last;
}

fn compute_pipeline(base: int, rounds: int) -> int {
    let factor = 3;
    let offset = 7;
    let scale = |x: &int| -> int { (*x) * factor + offset };
    let scaled = apply_cap(scale, base);

    let mut acc = 0;
    let step = 5;
    let folded = repeat_apply(|idx: &int| -> int {
        acc = acc + *idx + step;
        return acc;
    }, rounds);

    return scaled + folded + acc;
}

fn main() -> int {
    let res = compute_pipeline(12, 10);
    if res > 0 {
        return 0;
    }
    return 1;
}
"#;

const SEMA_BENCH_SRC: &str = r#"
struct Point {
    x: int,
    y: int,
}

fn sum_range(limit: int, step: int) -> int {
    let mut acc = 0;
    let mut i = 0;
    while i < limit {
        let mut p = Point { x: i, y: i + step };
        let r = &p.x;
        acc = acc + *r + p.y;
        i = i + 1;
    }
    return acc;
}

fn main() -> int {
    let total = sum_range(64, 3);
    if total > 0 {
        return 0;
    }
    return 1;
}
"#;

fn bench_compiler_pipeline(c_bench: &mut Criterion) {
    let mut group = c_bench.benchmark_group("neuroaster_pipeline");
    group.throughput(Throughput::Bytes(BENCH_SRC.len() as u64));

    group.bench_function("1_parse_source", |b| {
        b.iter(|| {
            let ast = parse_source(black_box(BENCH_SRC)).expect("parse");
            black_box(ast);
        });
    });

    let sema_parsed = parse_source(SEMA_BENCH_SRC).expect("parse sema bench");
    group.bench_function("2_sema_typecheck", |b| {
        b.iter(|| {
            let res = sema::check(black_box(&sema_parsed)).expect("sema");
            black_box(res);
        });
    });

    let parsed = parse_source(BENCH_SRC).expect("parse");

    group.bench_function("3_monomorphize_hrtb", |b| {
        b.iter(|| {
            let mono = specialize_generic_fns(black_box(&parsed));
            black_box(mono);
        });
    });

    let mono = specialize_generic_fns(&parsed);

    group.bench_function("4_codegen_c", |b| {
        b.iter(|| {
            let out = emit_c(black_box(&mono)).expect("emit_c");
            black_box(out);
        });
    });

    group.bench_function("5_codegen_llvm_ir", |b| {
        b.iter(|| {
            let out = emit_llvm(black_box(&mono)).expect("emit_llvm");
            black_box(out);
        });
    });

    group.bench_function("6_codegen_wasm_wat", |b| {
        b.iter(|| {
            let out = emit_wasm(black_box(&mono)).expect("emit_wasm");
            black_box(out);
        });
    });

    group.bench_function("7_full_pipeline_all_targets", |b| {
        b.iter(|| {
            let ast = parse_source(black_box(BENCH_SRC)).expect("parse");
            let spec = specialize_generic_fns(&ast);
            let c_out = emit_c(&spec).expect("emit_c");
            let ll_out = emit_llvm(&spec).expect("emit_llvm");
            let wat_out = emit_wasm(&spec).expect("emit_wasm");
            black_box((c_out, ll_out, wat_out));
        });
    });

    group.finish();
}

criterion_group!(benches, bench_compiler_pipeline);
criterion_main!(benches);
