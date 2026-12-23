//! `asterpkg build` — resolve deps, copy sources, invoke asterc, link via gcc.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::dep_graph;
use crate::manifest;

/// Strip `mod X;` and `use X::Y;` lines from main.ast before combining.
/// Aster does not (yet) resolve modules natively — asterpkg handles
/// dependencies via textual inclusion in combined.ast. Stripping these
/// directives prevents spurious `duplicate function` errors from
/// `mod X; use X::foo;` when foo also lands in root via dep source.
fn strip_mod_use(src: &str) -> String {
    src.lines()
        .filter(|line| {
            let t = line.trim();
            !((t.starts_with("mod ") && t.ends_with(';')) ||
              (t.starts_with("use ") && t.ends_with(';')))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn build(project_dir: &Path, target: &str) -> Result<PathBuf, String> {
    if target == "stm32f4" {
        return build_stm32f4(project_dir);
    }
    if target == "avr-elf" {
        return build_avr_bare(project_dir);
    }
    if target != "host" {
        return Err(format!("target {} not yet implemented (only host and stm32f4 work in v0.1)", target));
    }
    let manifest_path = project_dir.join("aster.toml");
    let manifest = manifest::parse_file(&manifest_path)?;

    let mut ffi_libs: Vec<String> = manifest
        .dependencies
        .values()
        .filter_map(|d| d.ffi().map(|(lib, _)| lib.to_string()))
        .collect();

    let build_dir = project_dir.join(".asterpkg").join("build");
    fs::create_dir_all(&build_dir).map_err(|e| format!("cannot create build dir: {}", e))?;
    for spec in manifest.bindgen.values() {
        if let Some(lib) = &spec.lib {
            if !ffi_libs.contains(lib) {
                ffi_libs.push(lib.clone());
            }
        }
    }

    // --- Run [bindgen] header -> .ast generation ---
    let mut bindgen_sources: Vec<(String, String)> = Vec::new();
    for (name, spec) in &manifest.bindgen {
        let header_path = project_dir.join(&spec.header);
        let raw_header = fs::read_to_string(&header_path).map_err(|e| {
            format!(
                "bindgen `{}`: cannot read header `{}`: {}",
                name,
                header_path.display(),
                e
            )
        })?;
        let generated_ast =
            aster_bindgen::generate_bindings_with_clang(&spec.header, &header_path, &raw_header, spec.lib.as_deref(), spec.clang)?;
        let out_rel = spec
            .out
            .clone()
            .unwrap_or_else(|| format!(".asterpkg/build/bindgen_{}.ast", name));
        let out_path = project_dir.join(&out_rel);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create bindgen output dir: {}", e))?;
        }
        fs::write(&out_path, &generated_ast)
            .map_err(|e| format!("cannot write bindgen output `{}`: {}", out_path.display(), e))?;
        println!("  bindgen: {} -> {}", spec.header, display_path(&out_path));
        bindgen_sources.push((name.clone(), generated_ast));
    }

    // --- Resolve deps ---
    let graph = dep_graph::resolve(&manifest, project_dir)?;
    println!("resolved {} dependencies", graph.nodes.len());

    // --- Copy deps ---
    for node in &graph.nodes {
        let content = fs::read_to_string(&node.source)
            .map_err(|e| format!("cannot read {}: {}", node.source.display(), e))?;
        fs::write(&node.build_target, content)
            .map_err(|e| format!("cannot write {}: {}", node.build_target.display(), e))?;
        println!("  copy dep: {} -> {}", node.name, display_path(&node.build_target));
    }

    // --- Copy main ---
    let main_src = project_dir.join(&manifest.entry.main);
    if !main_src.exists() {
        return Err(format!(
            "entry point `{}` not found at `{}`",
            manifest.entry.main,
            main_src.display()
        ));
    }
    let main_content =
        fs::read_to_string(&main_src).map_err(|e| format!("cannot read {}: {}", main_src.display(), e))?;
    let main_build = build_dir.join("main.ast");
    fs::write(&main_build, &main_content)
        .map_err(|e| format!("cannot write {}: {}", main_build.display(), e))?;
    println!("  copy main: {}", display_path(&main_build));

    // Textual inclusion (no `mod` in Aster yet): concatenate
    // dep sources + main into combined.ast so main sees all symbols.
    let mut combined = String::new();
    for (bname, bsrc) in &bindgen_sources {
        combined.push_str(&format!("// === bindgen: {} ===\n", bname));
        combined.push_str(bsrc);
        combined.push('\n');
    }
    for node in &graph.nodes {
        let dep_src = fs::read_to_string(&node.build_target)
            .map_err(|e| format!("cannot read dep {}: {}", node.name, e))?;
        combined.push_str(&format!("// === dep: {} ===\n", node.name));
        combined.push_str(&dep_src);
        combined.push('\n');
    }
    let main_clean = strip_mod_use(&main_content);
    combined.push_str(&main_clean);
    let combined_path = build_dir.join("combined.ast");
    fs::write(&combined_path, &combined)
        .map_err(|e| format!("cannot write combined.ast: {}", e))?;

    // --- Emit C via asterc ---
    let asterc = find_asterc()?;
    println!("using asterc: {}", display_path(&asterc));
    let c_file = build_dir.join("main.c");
    println!("compiling: {} --target host --emit c -o {}", display_path(&main_build), display_path(&c_file));
    let output = Command::new(&asterc)
        .arg(&combined_path)
        .args(["--target", "host", "--emit", "c"])
        .arg("-o")
        .arg(&c_file)
        .output()
        .map_err(|e| format!("failed to run asterc: {}", e))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut msg = String::from("asterc failed:");
        if !stdout.trim().is_empty() {
            msg.push_str(&format!("\n--- stdout ---\n{}", stdout));
        }
        if !stderr.trim().is_empty() {
            msg.push_str(&format!("\n--- stderr ---\n{}", stderr));
        }
        return Err(msg);
    }
    println!("  wrote C: {}", display_path(&c_file));

    // --- Link via gcc ---
    let (ext_archive, mem_archive) = find_stdlib_archives(&asterc)?;
    let exe_name = if cfg!(windows) {
        format!("{}.exe", manifest.package.name)
    } else {
        manifest.package.name.clone()
    };
    let exe_path = project_dir.join(exe_name);
    println!("linking: {} -> {}", display_path(&c_file), display_path(&exe_path));
    // Compiler chain matches asterc's link() (tools/asterc/src/main.rs):
    // zig cc -> clang -> gcc -> cc, with -O3 [-march=native].
    // ASTERC_CC=zig|gcc|clang|cc forces one compiler, no fallback.
    // ASTERC_PORTABLE=1 uses -O3 only (portable across x86-64-v2).
    let portable = std::env::var("ASTERC_PORTABLE")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let opt_flags: Vec<&str> = if portable {
        vec!["-O3"]
    } else {
        vec!["-O3", "-march=native"]
    };

    let chain: Vec<Vec<String>> = if let Ok(env_cc) = std::env::var("ASTERC_CC") {
        match env_cc.as_str() {
            "zig" => vec![vec!["zig".into(), "cc".into()]],
            "gcc" => vec![vec!["gcc".into()]],
            "clang" => vec![vec!["clang".into()]],
            "cc" => vec![vec!["cc".into()]],
            other => vec![vec![other.to_string()]],
        }
    } else {
        vec![
            vec!["zig".into(), "cc".into()],
            vec!["clang".into()],
            vec!["gcc".into()],
            vec!["cc".into()],
        ]
    };

    let mut linked = false;
    let mut last_err = String::from("no compiler attempted");
    for argv in &chain {
        let mut cmd = Command::new(&argv[0]);
        for a in &argv[1..] { cmd.arg(a); }
        for f in &opt_flags { cmd.arg(f); }
        cmd.arg("-Wno-incompatible-pointer-types");
        cmd.arg(&c_file);
        cmd.arg(&ext_archive);
        cmd.arg(&mem_archive);
        cmd.arg("-lm");
        for lib in &ffi_libs {
            cmd.arg(lib);
        }
        cmd.arg("-o");
        cmd.arg(&exe_path);
        match cmd.output() {
            Ok(o) if o.status.success() => {
                println!("linked {} (via {})", display_path(&exe_path), argv.join(" "));
                linked = true;
                break;
            }
            Ok(o) => {
                let stderr = String::from_utf8_lossy(&o.stderr);
                let first: String = stderr.lines()
                    .filter(|l| !l.trim().is_empty() && !l.contains("warning:"))
                    .take(3).collect::<Vec<_>>().join(" | ");
                eprintln!("{} failed: {}", argv.join(" "), first);
                last_err = format!("{}: {}", argv.join(" "), first);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                last_err = format!("{}: not found", argv.join(" "));
            }
            Err(e) => {
                eprintln!("cannot run {}: {}", argv.join(" "), e);
                last_err = format!("{}: {}", argv.join(" "), e);
            }
        }
    }
    if !linked {
        return Err(format!(
            "all C compilers failed (chain: {}). Last error: {}",
            chain.iter().map(|c| c.join(" ")).collect::<Vec<_>>().join(", "),
            last_err
        ));
    }
    println!("built: {}", display_path(&exe_path));

    // --- Write aster.lock ---
    crate::lock::write(project_dir, &graph)?;
    println!("wrote aster.lock");

    Ok(exe_path)
}

/// Strip Windows extended-path prefix (`\\?\`) for cleaner log/error output.
pub(crate) fn display_path(p: &std::path::Path) -> String {
    let s = p.display().to_string();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

fn find_asterc() -> Result<PathBuf, String> {
    // Priority order — sibling of asterpkg.exe wins over PATH because
    // asterpkg and asterc are always built together (target/release/).
    // A stale asterc on PATH (from an old install) would silently
    // succeed on old features but fail on recent parser additions.
    if let Ok(p) = std::env::var("ASTERC") {
        let pb = PathBuf::from(&p);
        if pb.exists() {
            return Ok(pb);
        }
    }
    if let Ok(self_exe) = std::env::current_exe() {
        if let Some(parent) = self_exe.parent() {
            let candidate = parent.join(if cfg!(windows) { "asterc.exe" } else { "asterc" });
            if candidate.exists() {
                return Ok(candidate);
            }
        }
    }
    if let Some(p) = which("asterc") {
        return Ok(p);
    }
    Err("asterc not found. Set ASTERC env var or ensure asterc is on PATH.".into())
}

/// Find the stdlib archives. Tries multiple locations in priority order:
///   1. ASTER_ROOT env var (explicit user override)
///   2. Sibling of asterc.exe's parent-parent-parent (source-tree layout:
///      <root>/target/release/asterc.exe → <root>/stdlib/)
///   3. Compile-time captured repo root (CARGO_MANIFEST_DIR/..) — works
///      even when asterpkg.exe was installed to ~/.cargo/bin via
///      `cargo install`, as long as the source repo still exists.
fn find_stdlib_archives(asterc: &Path) -> Result<(PathBuf, PathBuf), String> {
    let mut tried: Vec<PathBuf> = Vec::new();

    // Attempt 1: ASTER_ROOT env var
    if let Ok(r) = std::env::var("ASTER_ROOT") {
        tried.push(PathBuf::from(r));
    }

    // Attempt 2: source-tree layout (asterc's 3-levels-up)
    if let Some(p) = asterc.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
        tried.push(p.to_path_buf());
    }

    // Attempt 3: compile-time captured repo root (asterpkg/Cargo.toml is at
    // <repo>/asterpkg; so <repo> is CARGO_MANIFEST_DIR/..)
    let build_repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|p| p.to_path_buf());
    if let Some(p) = build_repo {
        if !tried.iter().any(|t| t == &p) {
            tried.push(p);
        }
    }

    for root in &tried {
        let ext = root.join("stdlib").join("libaster_ext.a");
        let mem = root.join("stdlib").join("libaster_mem.a");
        if ext.exists() && mem.exists() {
            return Ok((ext, mem));
        }
    }

    let mut msg = String::from("stdlib archives not found (`libaster_ext.a` + `libaster_mem.a`).\nTried:\n");
    for t in &tried {
        msg.push_str(&format!("  {}\\stdlib\\\n", display_path(t)));
    }
    msg.push_str("Fix: set ASTER_ROOT to the Aster repo root (directory containing stdlib/), e.g.\n");
    msg.push_str("  $env:ASTER_ROOT = \"C:\\path\\to\\NeuroAster-Next\"");
    Err(msg)
}

fn which(name: &str) -> Option<PathBuf> {
    let exts: Vec<&str> = if cfg!(windows) {
        vec!["", ".exe", ".bat", ".cmd"]
    } else {
        vec![""]
    };
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        for ext in &exts {
            let full = dir.join(format!("{}{}", name, ext));
            if full.is_file() {
                return Some(full);
            }
        }
    }
    None
}

fn build_stm32f4(project_dir: &Path) -> Result<PathBuf, String> {
    let manifest_path = project_dir.join("aster.toml");
    let manifest = manifest::parse_file(&manifest_path)?;

    let build_dir = project_dir.join(".asterpkg").join("build");
    fs::create_dir_all(&build_dir)
        .map_err(|e| format!("cannot create build dir: {}", e))?;

    let main_src = project_dir.join(&manifest.entry.main);
    if !main_src.exists() {
        return Err(format!(
            "entry point `{}` not found at `{}`",
            manifest.entry.main,
            main_src.display()
        ));
    }
    let main_build = build_dir.join("main.ast");
    let main_content = fs::read_to_string(&main_src)
        .map_err(|e| format!("cannot read {}: {}", main_src.display(), e))?;
    fs::write(&main_build, &main_content)
        .map_err(|e| format!("cannot write {}: {}", main_build.display(), e))?;

    let asterc = find_asterc()?;
    let c_file = build_dir.join("main.c");
    println!("emitting bare C: {} -> {}", display_path(&main_build), display_path(&c_file));
    let out = Command::new(&asterc)
        .arg(&main_build)
        .args(["--target", "bare"])
        .arg("-o")
        .arg(&c_file)
        .output()
        .map_err(|e| format!("failed to run asterc: {}", e))?;
    if !out.status.success() {
        return Err(format!(
            "asterc failed:{}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }

    let mcu_dir = find_mcu_dir(&asterc)?;
    let startup_s = mcu_dir.join("startup_stm32f4.s");
    let linker_ld = mcu_dir.join("stm32f4.ld");
    // Glob all .c files in the MCU package (gpio_hal.c, uart_hal.c,
    // spi_hal.c, adc_hal.c, timer_hal.c) so new peripherals are
    // linked without editing asterpkg.
    let mut mcu_c_files: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&mcu_dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("c") {
                mcu_c_files.push(p);
            }
        }
    }
    mcu_c_files.sort();

    if !startup_s.exists() {
        return Err(format!("startup file not found: {}", startup_s.display()));
    }
    if !linker_ld.exists() {
        return Err(format!("linker script not found: {}", linker_ld.display()));
    }

    let arm_gcc = which("arm-none-eabi-gcc").ok_or_else(|| {
        "arm-none-eabi-gcc not found in PATH. Install: winget install Arm.GnuArmEmbeddedToolchain".to_string()
    })?;

    let ffi_libs: Vec<String> = manifest
        .dependencies
        .values()
        .filter_map(|d| d.ffi().map(|(lib, _)| lib.to_string()))
        .collect();

    let elf_path = project_dir.join(format!("{}.elf", manifest.package.name));
    println!("linking STM32F4: {} -> {}", display_path(&c_file), display_path(&elf_path));

    let mut cmd = Command::new(&arm_gcc);
    cmd.args([
        "-mcpu=cortex-m4", "-mthumb", "-mfloat-abi=soft",
        "-O2", "-ffreestanding", "-nostdlib", "-nostartfiles",
        "-ffunction-sections", "-fdata-sections", "-Wl,--gc-sections",
        "-T",
    ]);
    cmd.arg(&linker_ld);
    cmd.arg("-I").arg(&mcu_dir);
    cmd.arg(&startup_s);
    for c in &mcu_c_files {
        cmd.arg(c);
    }
    cmd.arg(&c_file);
    for lib in &ffi_libs {
        cmd.arg(lib);
    }
    cmd.arg("-o").arg(&elf_path);

    let out = cmd.output()
        .map_err(|e| format!("failed to run {}: {}", arm_gcc.display(), e))?;
    if !out.status.success() {
        return Err(format!(
            "arm-none-eabi-gcc failed:{}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }

    println!("built: {}", display_path(&elf_path));
    Ok(elf_path)
}

fn find_mcu_dir(asterc: &Path) -> Result<PathBuf, String> {
    let mut tried: Vec<PathBuf> = Vec::new();
    if let Ok(r) = std::env::var("ASTER_ROOT") {
        tried.push(PathBuf::from(r).join("tools").join("mcu-stm32f4"));
    }
    if let Some(p) = asterc.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
        tried.push(p.join("tools").join("mcu-stm32f4"));
    }
    if let Some(p) = PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent() {
        tried.push(p.join("tools").join("mcu-stm32f4"));
    }
    for t in &tried {
        if t.join("startup_stm32f4.s").exists() && t.join("stm32f4.ld").exists() {
            return Ok(t.clone());
        }
    }
    let mut msg = String::from("STM32F4 package not found (tools/mcu-stm32f4/). Tried:");
    for t in &tried {
        msg.push_str(&format!("  {} ", display_path(t)));
    }
    msg.push_str(" Fix: set ASTER_ROOT to Aster repo root, or run asterpkg from the repo tree.");
    Err(msg)
}

fn build_avr_bare(project_dir: &Path) -> Result<PathBuf, String> {
    let manifest_path = project_dir.join("aster.toml");
    let manifest = manifest::parse_file(&manifest_path)?;

    let build_dir = project_dir.join(".asterpkg").join("build");
    fs::create_dir_all(&build_dir)
        .map_err(|e| format!("cannot create build dir: {}", e))?;

    let main_src = project_dir.join(&manifest.entry.main);
    if !main_src.exists() {
        return Err(format!(
            "entry point `{}` not found at `{}`",
            manifest.entry.main,
            main_src.display()
        ));
    }
    let main_build = build_dir.join("main.ast");
    let main_content = fs::read_to_string(&main_src)
        .map_err(|e| format!("cannot read {}: {}", main_src.display(), e))?;
    fs::write(&main_build, &main_content)
        .map_err(|e| format!("cannot write {}: {}", main_build.display(), e))?;

    let asterc = find_asterc()?;
    let c_file = build_dir.join("main.c");
    println!("emitting bare C: {} -> {}", display_path(&main_build), display_path(&c_file));
    let out = Command::new(&asterc)
        .arg(&main_build)
        .args(["--target", "bare"])
        .arg("-o")
        .arg(&c_file)
        .output()
        .map_err(|e| format!("failed to run asterc: {}", e))?;
    if !out.status.success() {
        return Err(format!(
            "asterc failed:{}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }

    let mcu_dir = find_mcu_avr_dir(&asterc)?;
    let startup_s = mcu_dir.join("startup_avr.s");
    let linker_ld = mcu_dir.join("atmega328p.ld");

    if !startup_s.exists() {
        return Err(format!("startup file not found: {}", startup_s.display()));
    }
    if !linker_ld.exists() {
        return Err(format!("linker script not found: {}", linker_ld.display()));
    }

    let avr_gcc = which("avr-gcc").ok_or_else(|| {
        "avr-gcc not found in PATH.".to_string()
    })?;

    let mut mcu_c_files: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = fs::read_dir(&mcu_dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("c") {
                mcu_c_files.push(p);
            }
        }
    }
    mcu_c_files.sort();

    let elf_path = project_dir.join(format!("{}.elf", manifest.package.name));
    let hex_path = project_dir.join(format!("{}.hex", manifest.package.name));
    println!("linking AVR: {} -> {}", display_path(&c_file), display_path(&elf_path));

    let mut cmd = Command::new(&avr_gcc);
    cmd.args([
        "-mmcu=atmega328p",
        "-Os",
        "-ffreestanding",
        "-nostdlib",
        "-nostartfiles",
        "-ffunction-sections",
        "-fdata-sections",
        "-Wl,--gc-sections",
    ]);
    cmd.arg("-T").arg(&linker_ld);
    cmd.arg("-I").arg(&mcu_dir);
    cmd.arg(&startup_s);
    for c in &mcu_c_files {
        cmd.arg(c);
    }
    cmd.arg(&c_file);
    cmd.arg("-lgcc");
    cmd.arg("-o").arg(&elf_path);

    let out = cmd.output()
        .map_err(|e| format!("failed to run avr-gcc: {}", e))?;
    if !out.status.success() {
        return Err(format!(
            "avr-gcc failed:{}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }

    if let Some(avr_objcopy) = which("avr-objcopy") {
        let _ = Command::new(&avr_objcopy)
            .args(["-O", "ihex"])
            .arg(&elf_path)
            .arg(&hex_path)
            .output();
    }

    println!("built: {} ({})", display_path(&elf_path), display_path(&hex_path));
    Ok(elf_path)
}

fn find_mcu_avr_dir(asterc: &Path) -> Result<PathBuf, String> {
    let mut tried: Vec<PathBuf> = Vec::new();
    if let Ok(r) = std::env::var("ASTER_ROOT") {
        tried.push(PathBuf::from(r).join("tools").join("mcu-avr"));
    }
    if let Some(p) = asterc.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
        tried.push(p.join("tools").join("mcu-avr"));
    }
    if let Some(p) = PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent() {
        tried.push(p.join("tools").join("mcu-avr"));
    }
    for t in &tried {
        if t.join("startup_avr.s").exists() && t.join("atmega328p.ld").exists() {
            return Ok(t.clone());
        }
    }
    let mut msg = String::from("AVR MCU package not found (tools/mcu-avr/). Tried:");
    for t in &tried {
        msg.push_str(&format!(" {}", display_path(t)));
    }
    Err(msg)
}
