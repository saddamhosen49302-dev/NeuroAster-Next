//! End-to-end integration test for asterpkg.
//!
//! Most tests build a small Aster project end-to-end. They require `asterc.exe`
//! at `<repo>/target/release/`. Set ASTERC env var to override.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn find_repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn find_asterc() -> Option<PathBuf> {
    if let Ok(p) = env::var("ASTERC") {
        let pb = PathBuf::from(&p);
        if pb.exists() { return Some(pb); }
    }
    let release = find_repo_root().join("target").join("release").join(
        if cfg!(windows) { "asterc.exe" } else { "asterc" });
    if release.exists() { return Some(release); }
    None
}

fn find_asterpkg() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_asterpkg"))
}

fn tmpdir(tag: &str) -> PathBuf {
    let d = env::temp_dir().join(format!("asterpkg_it_{}_{}", tag, std::process::id()));
    fs::remove_dir_all(&d).ok();
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn new_scaffolds_package() {
    let root = tmpdir("new");
    let out = Command::new(find_asterpkg())
        .args(["new", "demo"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(out.status.success(), "new failed: {:?}", String::from_utf8_lossy(&out.stderr));
    assert!(root.join("demo/aster.toml").exists(), "missing aster.toml");
    assert!(root.join("demo/src/main.ast").exists(), "missing src/main.ast");
    assert!(root.join("demo/.gitignore").exists(), "missing .gitignore");
    fs::remove_dir_all(&root).ok();
}

#[test]
fn new_rejects_duplicate() {
    let root = tmpdir("dup");
    fs::create_dir_all(root.join("demo")).unwrap();
    let out = Command::new(find_asterpkg())
        .args(["new", "demo"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!out.status.success(), "should reject existing dir");
    fs::remove_dir_all(&root).ok();
}

#[test]
fn new_rejects_invalid_name() {
    let root = tmpdir("invalid");
    let out = Command::new(find_asterpkg())
        .args(["new", "9bad"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!out.status.success(), "should reject name starting with digit");
    fs::remove_dir_all(&root).ok();
}

#[test]
fn build_and_run_single_package() {
    let asterc = match find_asterc() {
        Some(p) => p,
        None => { eprintln!("SKIP: asterc not found (set ASTERC or build target/release)"); return; }
    };
    let root = tmpdir("single");
    let out = Command::new(find_asterpkg()).args(["new", "hello"])
        .current_dir(&root).output().unwrap();
    assert!(out.status.success(), "new failed");

    let hello_dir = root.join("hello");
    let out = Command::new(find_asterpkg()).arg("build")
        .env("ASTERC", &asterc).current_dir(&hello_dir).output().unwrap();
    assert!(out.status.success(), "build failed: {}", String::from_utf8_lossy(&out.stderr));

    let exe = hello_dir.join(if cfg!(windows) { "hello.exe" } else { "hello" });
    assert!(exe.exists(), "exe not produced at {}", exe.display());

    let out = Command::new(find_asterpkg()).arg("run")
        .env("ASTERC", &asterc).current_dir(&hello_dir).output().unwrap();
    assert!(out.status.success(), "run failed");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("42"), "expected `42` in output, got: {}", stdout);

    fs::remove_dir_all(&root).ok();
}

#[test]
fn build_2_package_with_dep() {
    let asterc = match find_asterc() {
        Some(p) => p,
        None => { eprintln!("SKIP: asterc not found"); return; }
    };
    let root = tmpdir("twopkg");
    fs::create_dir_all(root.join("helper/src")).unwrap();
    fs::write(root.join("helper/aster.toml"), "[package]\nname=\"helper\"\nversion=\"0.1.0\"\n").unwrap();
    fs::write(root.join("helper/src/lib.ast"), "pub fn greet(n: int) -> int { return n + 1; }\n").unwrap();
    fs::create_dir_all(root.join("demo/src")).unwrap();
    fs::write(root.join("demo/aster.toml"),
        "[package]\nname=\"demo\"\nversion=\"0.1.0\"\n\n[dependencies]\nhelper = { path = \"../helper\" }\n").unwrap();
    fs::write(root.join("demo/src/main.ast"),
        "mod helper;\nuse helper::greet;\n\nfn main() -> int {\n    print_int(greet(41));\n    return 0;\n}\n").unwrap();

    let out = Command::new(find_asterpkg()).arg("build")
        .env("ASTERC", &asterc).current_dir(root.join("demo")).output().unwrap();
    assert!(out.status.success(), "build failed: {}", String::from_utf8_lossy(&out.stderr));

    let demo_exe = root.join("demo").join(if cfg!(windows) { "demo.exe" } else { "demo" });
    assert!(demo_exe.exists(), "demo exe not produced");

    fs::remove_dir_all(&root).ok();
}

#[test]
fn aster_lock_written() {
    let asterc = match find_asterc() {
        Some(p) => p,
        None => { eprintln!("SKIP: asterc not found"); return; }
    };
    let root = tmpdir("lock");
    fs::create_dir_all(root.join("helper/src")).unwrap();
    fs::write(root.join("helper/aster.toml"), "[package]\nname=\"helper\"\nversion=\"0.1.0\"\n").unwrap();
    fs::write(root.join("helper/src/lib.ast"), "pub fn x() -> int { return 1; }\n").unwrap();
    fs::create_dir_all(root.join("demo/src")).unwrap();
    fs::write(root.join("demo/aster.toml"),
        "[package]\nname=\"demo\"\nversion=\"0.1.0\"\n\n[dependencies]\nhelper = { path = \"../helper\" }\n").unwrap();
    fs::write(root.join("demo/src/main.ast"),
        "mod helper;\nfn main() -> int { return 0; }\n").unwrap();

    let out = Command::new(find_asterpkg()).arg("build")
        .env("ASTERC", &asterc).current_dir(root.join("demo")).output().unwrap();
    assert!(out.status.success(), "build failed: {}", String::from_utf8_lossy(&out.stderr));

    let lock_path = root.join("demo/aster.lock");
    assert!(lock_path.exists(), "aster.lock not written");
    let lock = fs::read_to_string(&lock_path).unwrap();
    assert!(lock.contains("\"version\": 1"), "bad lock: {}", lock);
    assert!(lock.contains("\"helper\""), "missing dep in lock: {}", lock);

    fs::remove_dir_all(&root).ok();
}

#[test]
fn build_with_bindgen_c_header() {
    let asterc = match find_asterc() {
        Some(p) => p,
        None => { eprintln!("SKIP: asterc not found"); return; }
    };
    let root = tmpdir("bindgen");
    let out = Command::new(find_asterpkg()).args(["new", "hw_bindgen"])
        .current_dir(&root).output().unwrap();
    assert!(out.status.success(), "new failed");

    let proj = root.join("hw_bindgen");
    fs::create_dir_all(proj.join("include")).unwrap();
    fs::write(
        proj.join("include").join("sensor.h"),
        "#define SENSOR_MAGIC 99\ntypedef struct { int pin; } PinCfg;\nint dummy_sensor(PinCfg cfg);\n",
    ).unwrap();

    fs::write(
        proj.join("aster.toml"),
        "[package]\nname = \"hw_bindgen\"\nversion = \"0.1.0\"\n\n[bindgen]\nsensor = { header = \"include/sensor.h\", out = \"src/sensor_ffi.ast\" }\n",
    ).unwrap();

    fs::write(
        proj.join("src").join("main.ast"),
        "fn main() -> int {\n    let x: int = SENSOR_MAGIC();\n    return x - 99;\n}\n",
    ).unwrap();

    let out = Command::new(find_asterpkg()).arg("build")
        .env("ASTERC", &asterc).current_dir(&proj).output().unwrap();
    assert!(
        out.status.success(),
        "bindgen build failed: {}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let gen_ast = proj.join("src").join("sensor_ffi.ast");
    assert!(gen_ast.exists(), "expected generated src/sensor_ffi.ast");
    let gen_text = fs::read_to_string(&gen_ast).unwrap();
    assert!(gen_text.contains("pub fn SENSOR_MAGIC() -> int { return 99; }"));
    assert!(gen_text.contains("pub struct PinCfg {"));
    assert!(gen_text.contains("fn dummy_sensor(cfg: PinCfg) -> int;"));

    fs::remove_dir_all(&root).ok();
}