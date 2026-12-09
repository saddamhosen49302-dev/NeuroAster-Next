use aster_compiler::manifest::{CompileTarget, ModuleResolver};
use aster_compiler::static_safety::{
    ArrayAccessCheck, FunctionFrameSummary, IntRange, StaticSafetyAnalyzer, TargetMemoryBudget,
};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn make_temp_workspace(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock drift")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("aster_e2e_{}_{}", prefix, nanos));
    let stdlib_dir = dir.join("stdlib");
    fs::create_dir_all(dir.join("src")).expect("create src dir");
    fs::create_dir_all(&stdlib_dir).expect("create stdlib dir");

    for module in ["hal", "io", "math"] {
        fs::write(
            stdlib_dir.join(format!("{}.ast", module)),
            format!("// {} interface\n", module),
        )
        .expect("write .ast");
        fs::write(
            stdlib_dir.join(format!("{}_8085.asm", module)),
            format!("; {} 8085 driver\n", module),
        )
        .expect("write _8085.asm");
        fs::write(
            stdlib_dir.join(format!("{}_native.c", module)),
            format!("/* {} native C driver */\n", module),
        )
        .expect("write _native.c");
        fs::write(
            stdlib_dir.join(format!("{}.c", module)),
            format!("/* {} C driver */\n", module),
        )
        .expect("write .c");
    }
    dir
}

#[test]
fn e2e_8085_manifest_and_stdlib_resolution() {
    let root = make_temp_workspace("8085_ok");
    let manifest_path = root.join("aster.toml");

    let toml_src = r#"
[package]
name = "sensor_node_8085"
version = "0.1.0"
edition = "2026"
target = "8085"
entry = "src/main.ast"

[dependencies]
std = "0.1"

[target.8085.hal]
ppi_base = 0x8100
usart_base = 0x8110
adc_base = 0x8120
"#;
    fs::write(&manifest_path, toml_src).expect("write aster.toml");
    fs::write(
        root.join("src/main.ast"),
        "import std::hal;\nimport std::io;\nimport std::math;\nfn main() {}\n",
    )
    .expect("write main.ast");

    let manifest = ModuleResolver::load_manifest(&manifest_path).expect("parse aster.toml");
    assert_eq!(manifest.package.name, "sensor_node_8085");
    assert_eq!(manifest.package.target, CompileTarget::I8085);
    assert_eq!(manifest.target.i8085.as_ref().unwrap().hal.as_ref().unwrap().ppi_base, 0x8100);
    assert_eq!(manifest.target.i8085.as_ref().unwrap().hal.as_ref().unwrap().usart_base, 0x8110);
    assert_eq!(manifest.target.i8085.as_ref().unwrap().hal.as_ref().unwrap().adc_base, 0x8120);

    let mut resolver = ModuleResolver::new(&root, root.join("stdlib"), CompileTarget::I8085);
    let hal = resolver
        .resolve_import("std::hal")
        .expect("resolve std::hal")
        .expect("some std::hal");
    let io = resolver
        .resolve_import("std::io")
        .expect("resolve std::io")
        .expect("some std::io");
    let math = resolver
        .resolve_import("std::math")
        .expect("resolve std::math")
        .expect("some std::math");

    assert!(hal.ast_interface.ends_with("hal.ast"));
    assert_eq!(
        hal.native_impl.as_ref().and_then(|p| p.extension()).and_then(|e| e.to_str()),
        Some("asm")
    );
    assert_eq!(
        io.native_impl.as_ref().and_then(|p| p.extension()).and_then(|e| e.to_str()),
        Some("asm")
    );
    assert_eq!(
        math.native_impl.as_ref().and_then(|p| p.extension()).and_then(|e| e.to_str()),
        Some("asm")
    );

    let mut analyzer = StaticSafetyAnalyzer::new(TargetMemoryBudget::intel_8085());
    analyzer.register_function(FunctionFrameSummary {
        name: "main".into(),
        local_bytes: 12,
        saved_reg_pairs: 2,
        callees: BTreeSet::from(["read_adc_avg".into()]),
    });
    analyzer.register_function(FunctionFrameSummary {
        name: "read_adc_avg".into(),
        local_bytes: 8,
        saved_reg_pairs: 3,
        callees: BTreeSet::from(["std::hal".into(), "std::math".into()]),
    });
    analyzer.register_array_access(ArrayAccessCheck {
        function: "read_adc_avg".into(),
        array_name: "ring_buf".into(),
        array_len: 16,
        index_range: IntRange::range(0, 15),
    });

    let worst_stack = analyzer.verify_all("main").expect("safety checks should pass");
    assert!(worst_stack <= 128, "expected <= 128B, got {}B", worst_stack);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn e2e_native_c_target_driver_resolution() {
    let root = make_temp_workspace("native_c");
    let mut resolver = ModuleResolver::new(&root, root.join("stdlib"), CompileTarget::NativeC);

    let hal = resolver
        .resolve_import("std::hal")
        .expect("resolve std::hal")
        .expect("some std::hal");

    assert_eq!(
        hal.native_impl.as_ref().and_then(|p| p.extension()).and_then(|e| e.to_str()),
        Some("c")
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn e2e_rejects_8085_stack_overflow_recursion_and_oob() {
    let mut analyzer = StaticSafetyAnalyzer::new(TargetMemoryBudget::intel_8085());

    analyzer.register_function(FunctionFrameSummary {
        name: "main".into(),
        local_bytes: 64,
        saved_reg_pairs: 4,
        callees: BTreeSet::from(["worker".into()]),
    });
    analyzer.register_function(FunctionFrameSummary {
        name: "worker".into(),
        local_bytes: 60,
        saved_reg_pairs: 4,
        callees: BTreeSet::from(["recursive_helper".into()]),
    });
    analyzer.register_function(FunctionFrameSummary {
        name: "recursive_helper".into(),
        local_bytes: 4,
        saved_reg_pairs: 1,
        callees: BTreeSet::from(["recursive_helper".into()]),
    });

    analyzer.register_array_access(ArrayAccessCheck {
        function: "worker".into(),
        array_name: "lookup_lut".into(),
        array_len: 8,
        index_range: IntRange::range(-1, 8),
    });

    let errors = analyzer.verify_all("main").expect_err("must fail safety checks");
    let codes: BTreeSet<&str> = errors.iter().map(|e| e.code).collect();

    assert!(codes.contains("E0901"), "missing E0901 negative index error");
    assert!(codes.contains("E0902"), "missing E0902 upper OOB error");
    assert!(codes.contains("E0903"), "missing E0903 stack overflow error");
    assert!(codes.contains("E0904"), "missing E0904 recursion cycle error");
}
