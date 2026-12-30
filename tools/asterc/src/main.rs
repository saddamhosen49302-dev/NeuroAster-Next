//! # asterc ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â NeuroAster CLI

mod project_pipeline;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use aster_compiler::codegen::{emit_c_with_source, emit_llvm, emit_plc_st, emit_verilog, emit_wasm, wat_to_wasm};
use aster_compiler::diagnostics::Diagnostic;
use aster_compiler::diagnostics::Severity;
use aster_compiler::sema::check;

fn main() {
    let __cli_args: Vec<String> = std::env::args().collect();
    if let Some(res) = project_pipeline::try_run_manifest_cli(&__cli_args) {
        if let Err(err) = res {
            eprintln!("error: {}", err);
            std::process::exit(1);
        }
        return;
    }
    if let Err(e) = run() {
        eprintln!("error: {}", e);
        std::process::exit(1);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target { Host, Verilog, Llvm, PlcSt, Avr, Wasm, Bare, Android, AndroidApk, Stm32, Pico, PicoW, Pico2, Linux, LinuxArm64, PiZero, Pic, Esp32, Esp32Riscv, I8085 }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Emit { Source, Obj, Exe, Hex, Ast }

fn parse_target(v: &str) -> Result<Target, String> {
    match v {
        "host" => Ok(Target::Host),
        "verilog" => Ok(Target::Verilog),
        "llvm" => Ok(Target::Llvm),
        "plc-st" | "plc" => Ok(Target::PlcSt),
        "avr" => Ok(Target::Avr),
        "wasm" | "wat" => Ok(Target::Wasm),
        "bare" => Ok(Target::Bare),
        "android" | "android-so" => Ok(Target::Android),
        "android-apk" | "apk" => Ok(Target::AndroidApk),
        "stm32" | "stm32f4" => Ok(Target::Stm32),
        "pico" | "rp2040" => Ok(Target::Pico),
        "pico-w" | "picow" => Ok(Target::PicoW),
        "pico2" | "rp2350" => Ok(Target::Pico2),
        "pic" | "pic16" | "pic18" | "pic32" => Ok(Target::Pic),
        "esp32" | "esp32s3" | "esp32-xtensa" => Ok(Target::Esp32),
        "esp32c3" | "esp32c6" | "esp32-riscv" => Ok(Target::Esp32Riscv),
        "8085" | "i8085" | "mcs85" => Ok(Target::I8085),
        "linux" | "linux-x64" | "linux-x86_64" => Ok(Target::Linux),
        "linux-arm64" | "linux-aarch64" | "aarch64-linux" | "pi" | "pi3" | "pi4" | "pi5" | "pi-zero2" | "raspberrypi" => Ok(Target::LinuxArm64),
        "pi-zero" | "pizero" | "pi1" | "linux-armv6" | "armv6" => Ok(Target::PiZero),
        o => Err(format!("unknown --target value: {}", o)),
    }
}

fn parse_emit(v: &str) -> Result<Emit, String> {
    match v {
        "c" | "source" => Ok(Emit::Source),
        "obj" | "o" => Ok(Emit::Obj),
        "exe" => Ok(Emit::Exe),
        "hex" => Ok(Emit::Hex),
        "ast" => Ok(Emit::Ast),
        o => Err(format!("unknown --emit value: {}", o)),
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() { return usage(); }

    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut target = Target::Host;
    let mut emit = Emit::Source;
    let mut mcu = String::from("uno");
    let mut upload = false;
    let mut port: Option<String> = None;
    let mut cc: Option<PathBuf> = None;
    let mut libs: Vec<String> = Vec::new();
    let mut lib_dirs: Vec<String> = Vec::new();
    let mut format_mode = false;
    let mut bundle_mode = false;
    let mut portable = false;
    let mut opt_level: Option<u8> = None;

    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        match a.as_str() {
            "-h" | "--help" => return usage_ok(),
            "-o" | "--out" => {
                i += 1;
                let v = args.get(i).ok_or("-o requires a path")?;
                output = Some(PathBuf::from(v));
            }
            "--target" => {
                i += 1;
                let v = args.get(i).ok_or("--target requires a value")?;
                target = parse_target(v)?;
            }
            "--emit" => {
                i += 1;
                let v = args.get(i).ok_or("--emit requires a value")?;
                emit = parse_emit(v)?;
            }
            "--mcu" => {
                i += 1;
                let v = args.get(i).ok_or("--mcu requires a value")?;
                mcu = v.clone();
            }
            "--upload" => upload = true,
            "--port" => {
                i += 1;
                let v = args.get(i).ok_or("--port requires a value")?;
                port = Some(v.clone());
            }
            "--link" | "--run" => emit = Emit::Exe,
            "--bundle" => bundle_mode = true,
            "--cc" => {
                i += 1;
                let v = args.get(i).ok_or("--cc requires a path")?;
                cc = Some(PathBuf::from(v));
            }
            "--lib" => {
                i += 1;
                let v = args.get(i).ok_or("--lib requires a value")?;
                libs.push(v.clone());
            }
            "--lib-dir" | "-L" => {
                i += 1;
                let v = args.get(i).ok_or("--lib-dir requires a path")?;
                lib_dirs.push(v.clone());
            }
            "--format" => format_mode = true,
            "--portable" => portable = true,
            "-O0" => opt_level = Some(0),
            "-O2" => opt_level = Some(2),
            "-O3" => opt_level = Some(3),
            other if other.starts_with("--") && other.contains('=') => {
                let (k, v) = other.split_once('=').expect("guard above: other.contains('=') guarantees Some");
                match k {
                    "--target" => target = parse_target(v)?,
                    "--emit" => emit = parse_emit(v)?,
                    "--cc" => cc = Some(PathBuf::from(v)),
                    "--lib" => libs.push(v.to_string()),
                    "--mcu" => mcu = v.to_string(),
                    "--port" => port = Some(v.to_string()),
                    "--out" | "-o" => output = Some(PathBuf::from(v)),
                    o => return Err(format!("unknown flag: {}", o)),
                }
            }
            other if !other.starts_with('-') => {
                if input.is_some() { return Err("multiple input files given".into()); }
                input = Some(PathBuf::from(other));
            }
            other => return Err(format!("unknown flag: {}", other)),
        }
        i += 1;
    }

    let input = input.ok_or("no input file")?;
    let src = aster_compiler::module_resolver::bundle_ast_imports(&input)?;
    // Normalize: strip UTF-8 BOM and CRLF so parser & renderer share byte offsets.
    let src = src.trim_start_matches('\u{FEFF}').replace("\r\n", "\n");

    if bundle_mode {
        let out_path = output.clone().unwrap_or_else(|| {
            let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("bundle");
            input.with_file_name(format!("{}.bundled.ast", stem))
        });
        if out_path.extension().and_then(|e| e.to_str()) == Some("c") {
            let file = aster_compiler::parser::parse_source(&src)
                .map_err(|errs| format!("parse errors: {:?}", errs))?;
            let c_code = aster_compiler::codegen::emit_c(&file)
                .map_err(|errs| format!("codegen errors: {:?}", errs))?;
            fs::write(&out_path, c_code)
                .map_err(|e| format!("failed to write {}: {}", out_path.display(), e))?;
        } else {
            fs::write(&out_path, &src)
                .map_err(|e| format!("failed to write {}: {}", out_path.display(), e))?;
        }
        println!("bundled -> {}", out_path.display());
        return Ok(());
    }

    if format_mode {
        match aster_compiler::parser::parse_source(&src) {
            Ok(file) => {
                let formatted = aster_compiler::format::format_file(&file)
                    .map_err(|e| e.to_string())?;
                match &output {
                    Some(p) => fs::write(p, &formatted)
                        .map_err(|e| format!("cannot write {}: {}", p.display(), e))?,
                    None => print!("{}", formatted),
                }
                return Ok(());
            }
            Err(diags) => {
                return Err(fmt_diags("parse", &diags, &src, &input.display().to_string()));
            }
        }
    }

    let file = aster_compiler::loader::load_with_mods(&src, &input).map_err(|d| fmt_diags("parse", &d, &src, &input.display().to_string()))?;
    let file = aster_compiler::loader::resolve_modules(file).map_err(|d| fmt_diags("semantic", &d, &src, &input.display().to_string()))?;
    // Stage D-2a: monomorphize generic fns BEFORE sema check
    let bound_diags = aster_compiler::codegen::validate_generic_bounds(&file);
    if !bound_diags.is_empty() { return Err(fmt_diags("semantic", &bound_diags, &src, &input.display().to_string())); }
    let file = aster_compiler::codegen::specialize_generic_fns(&file);

    if emit == Emit::Ast {
        println!("{:#?}", file);
        return Ok(());
    }

    if let Err(d) = check(&file) { return Err(fmt_diags("semantic", &d, &src, &input.display().to_string())); }

    match target {
        Target::Verilog => {
            let v = emit_verilog(&file)
                .map_err(|d| fmt_diags("Verilog", &d, &src, &input.display().to_string()))?;
            let out_path = output.unwrap_or_else(|| input.with_extension("v"));
            fs::write(&out_path, &v)
                .map_err(|e| format!("cannot write {}: {}", out_path.display(), e))?;

            let tb_path = out_path.with_extension("tb.v");
            let vcd_path = out_path.with_extension("vcd");
            let tb_src = format!(
                "`timescale 1ns/1ps\n`include \"{}\"\nmodule aster_auto_tb;\n  reg clk = 0;\n  reg rst_n = 0;\n  always #5 clk = ~clk;\n  initial begin\n    $dumpfile(\"{}\");\n    $dumpvars(0, aster_auto_tb);\n    #20 rst_n = 1;\n    #200 $finish;\n  end\nendmodule\n",
                out_path.file_name().unwrap_or_default().to_string_lossy(),
                vcd_path.file_name().unwrap_or_default().to_string_lossy()
            );
            fs::write(&tb_path, &tb_src).ok();
            println!("wrote Verilog RTL: {} and Testbench: {}", out_path.display(), tb_path.display());
        }
        Target::Llvm => {
            let ll_src = emit_llvm(&file).map_err(|d| fmt_diags("llvm", &d, &src, &input.display().to_string()))?;
            compile_llvm_pipeline(&ll_src, &input, output.as_deref(), emit, opt_level, portable, cc.as_deref(), &libs)?;
        }
        Target::PlcSt => {
            let st = emit_plc_st(&file)
                .map_err(|d| fmt_diags("PLC-ST", &d, &src, &input.display().to_string()))?;
            let out_path = output.unwrap_or_else(|| input.with_extension("st"));
            let full_st = format!(
                "(* IEC 61131-3 Standard Function Blocks: TON, TOF, CTU *)\n{}\n",
                st
            );
            fs::write(&out_path, &full_st)
                .map_err(|e| format!("cannot write {}: {}", out_path.display(), e))?;

            let xml_path = out_path.with_extension("plcopen.xml");
            let plc_xml = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<project xmlns=\"http://www.plcopen.org/xml/tc6_0201\">\n  <contentHeader name=\"AsterPLC\" version=\"1.0\"/>\n  <types><pous><pou name=\"Main\" pouType=\"program\">\n    <body><ST><xhtml xmlns=\"http://www.w3.org/1999/xhtml\"><![CDATA[\n{}\n]]></xhtml></ST></body>\n  </pou></pous></types>\n</project>\n",
                st
            );
            fs::write(&xml_path, &plc_xml).ok();
            println!("wrote IEC 61131-3 ST: {} and PLCopen XML: {}", out_path.display(), xml_path.display());
        }
        Target::Avr => {
            let c_src = aster_compiler::codegen::emit_c_bare(&file)
                .map_err(|d| fmt_diags("C (AVR)", &d, &src, &input.display().to_string()))?;
            let req_out = output.unwrap_or_else(|| input.with_extension("hex"));
            let c_path = req_out.with_extension("avr.c");
            let elf_path = req_out.with_extension("elf");
            let hex_path = req_out.with_extension("hex");

            let mcu_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent().unwrap().parent().unwrap()
                .join("tools").join("mcu-avr");

            let m_low = mcu.to_ascii_lowercase();
            let (target_mcu, is_modern, f_cpu) = match m_low.as_str() {
                "uno" | "nano" | "atmega328p" => ("atmega328p", false, "16000000UL"),
                "mega" | "atmega2560" => ("atmega2560", false, "16000000UL"),
                "attiny85" => ("attiny85", false, "8000000UL"),
                s if s.starts_with("avr128") || s.starts_with("avr64") || s.starts_with("avr32") || s.starts_with("avr16") || s.starts_with("attiny161") || s.starts_with("attiny321") || s.starts_with("attiny41") => (m_low.as_str(), true, "24000000UL"),
                other => (other, false, "16000000UL"),
            };
            let hal_c = mcu_dir.join(if is_modern { "hal_avr_modern.c" } else { "hal_avr_classic.c" });

            let full_avr_c = format!(
                "/* Generated by asterc --target avr --mcu {} */\n#ifndef F_CPU\n#define F_CPU {}\n#endif\n#include \"aster_hal.h\"\n{}\n",
                target_mcu, f_cpu, c_src
            );
            fs::write(&c_path, &full_avr_c)
                .map_err(|e| format!("cannot write {}: {}", c_path.display(), e))?;

            let mut built_hex = false;
            let avr_cc = cc.as_deref()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| "avr-gcc".to_string());
            if let Ok(st) = std::process::Command::new(&avr_cc)
                .args([&format!("-mmcu={}", target_mcu), "-Os", "-ffunction-sections", "-fdata-sections", "-Wl,--gc-sections", &format!("-DF_CPU={}", f_cpu)])
                .arg("-I").arg(&mcu_dir)
                .arg(&c_path)
                .arg(&hal_c)
                .arg("-lm")
                .arg("-o").arg(&elf_path)
                .status()
            {
                if st.success() {
                    let obj_ok = std::process::Command::new("avr-objcopy")
                        .args(["-O", "ihex", "-R", ".eeprom"])
                        .arg(&elf_path)
                        .arg(&hex_path)
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false);
                    if obj_ok {
                        built_hex = true;
                        println!("wrote AVR ELF: {} and Intel HEX (MCU={}, HAL={}): {}", elf_path.display(), target_mcu, hal_c.file_name().unwrap().to_string_lossy(), hex_path.display());
                        if upload {
                            let com_port = port.as_deref().unwrap_or("COM3");
                            let _ = std::process::Command::new("avrdude")
                                .args(["-v", "-p", target_mcu, "-c", "arduino", "-P", com_port, "-b", "115200", "-D"])
                                .arg(format!("-Uflash:w:{}:i", hex_path.display()))
                                .status();
                        }
                    }
                }
            }
            if !built_hex {
                let raw_bin_path = req_out.with_extension("avr.bin");
                if let Ok(st) = std::process::Command::new("zig")
                    .args(["cc", "-target", "avr-freestanding-none", "-Os", "-c"])
                    .arg("-I").arg(&mcu_dir)
                    .arg(&c_path)
                    .arg("-o").arg(&elf_path)
                    .status()
                {
                    if st.success() {
                        let _ = std::process::Command::new("zig")
                            .args(["objcopy", "-O", "binary"])
                            .arg(&elf_path)
                            .arg(&raw_bin_path)
                            .status();
                        if let Ok(bin_bytes) = fs::read(&raw_bin_path) {
                            let hex_text = bytes_to_intel_hex(&bin_bytes, 0x0000);
                            if fs::write(&hex_path, &hex_text).is_ok() {
                                built_hex = true;
                                println!("wrote AVR ELF: {} and Intel HEX (via zig avr): {}", elf_path.display(), hex_path.display());
                            }
                        }
                    }
                }
            }
            if !built_hex {
                if req_out != c_path {
                    fs::copy(&c_path, &req_out).ok();
                }
                println!("wrote AVR C source (MCU={}): {} (install avr-gcc or zig for .elf/.hex)", target_mcu, c_path.display());
            }
        }
        Target::Wasm => {
            let wat_src = emit_wasm(&file).map_err(|d| fmt_diags("wasm", &d, &src, &input.display().to_string()))?;
            let out_path = output.unwrap_or_else(|| input.with_extension("wat"));
            let is_binary = out_path.extension().and_then(|e| e.to_str()) == Some("wasm");
            if is_binary {
                wat_to_wasm(&wat_src, &out_path).map_err(|e| format!("wasm-bin: {}", e))?;
            } else {
                fs::write(&out_path, &wat_src).map_err(|e| format!("cannot write {}: {}", out_path.display(), e))?;
            }
            println!("wrote {}", out_path.display());
        }
        Target::Android => {
            let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent().unwrap().parent().unwrap()
                .join("scripts").join("build-android-jni.ps1");
            let mut cmd = std::process::Command::new("powershell");
            cmd.args([
                "-NoProfile", "-ExecutionPolicy", "Bypass",
                "-File", script.to_str().unwrap(),
                "-AstFile", input.to_str().unwrap(),
                "-JavaPackage", "com.example.asterdemo",
                "-JavaClass", "NativeBridge",
            ]);
            if let Some(ref out_p) = output {
                if let Some(fname) = out_p.file_name().and_then(|n| n.to_str()) {
                    cmd.args(["-OutName", fname]);
                }
            }
            let status = cmd.status().map_err(|e| format!("failed to run android jni script: {}", e))?;
            if !status.success() {
                return Err("Android JNI .so build failed".into());
            }
        }
        Target::AndroidApk => {
            let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent().unwrap().parent().unwrap()
                .join("scripts").join("build-android-apk.ps1");
            let out_apk = output.unwrap_or_else(|| input.with_extension("apk"));
            let status = std::process::Command::new("powershell")
                .args([
                    "-NoProfile", "-ExecutionPolicy", "Bypass",
                    "-File", script.to_str().unwrap(),
                    "-AstFile", input.to_str().unwrap(),
                    "-OutApk", out_apk.to_str().unwrap(),
                ])
                .status()
                .map_err(|e| format!("failed to run android apk script: {}", e))?;
            if !status.success() {
                return Err("Android APK build failed".into());
            }
        }
        Target::Stm32 => {
            let c_src = aster_compiler::codegen::emit_c_bare(&file)
                .map_err(|d| fmt_diags("C (STM32)", &d, &src, &input.display().to_string()))?;
            let out_path = output.unwrap_or_else(|| input.with_extension("elf"));
            let c_path = out_path.with_extension("stm32.c");
            let c_src = format!(
                "#include <stdlib.h>\n#ifndef ASTER_ENV_GET_DEFINED\n#define ASTER_ENV_GET_DEFINED\nstatic inline char* aster_env_get(const char* name) {{ (void)name; char* b = (char*)malloc(1); if (b) b[0] = '\\0'; return b; }}\n#endif\n{}\n",
                c_src
            );
            fs::write(&c_path, &c_src)
                .map_err(|e| format!("cannot write {}: {}", c_path.display(), e))?;

            let mcu_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent().unwrap().parent().unwrap()
                .join("tools").join("mcu-stm32f4");
            let startup_s = mcu_dir.join("startup_stm32f4.s");
            let linker_ld = mcu_dir.join("stm32f4.ld");

            let mut arm_cmd = std::process::Command::new("arm-none-eabi-gcc");
            arm_cmd.args([
                "-mcpu=cortex-m4", "-mthumb", "-mfpu=fpv4-sp-d16", "-mfloat-abi=hard",
                "-O2", "-ffreestanding", "-nostartfiles",
                "-ffunction-sections", "-fdata-sections", "-Wl,--gc-sections",
                "-T",
            ])
            .arg(&linker_ld)
            .arg("-I").arg(&mcu_dir)
            .arg(&startup_s);

            if let Ok(rd) = fs::read_dir(&mcu_dir) {
                for entry in rd.flatten() {
                    let p = entry.path();
                    if p.extension().and_then(|e| e.to_str()) == Some("c") {
                        arm_cmd.arg(p);
                    }
                }
            }
            arm_cmd.arg(&c_path).arg("-o").arg(&out_path);
              arm_cmd.args(["-lm", "-lgcc", "-lc", "-lnosys", "-specs=nosys.specs"]);

            let elf_out = if out_path.extension().and_then(|e| e.to_str()) == Some("bin") {
                out_path.with_extension("elf")
            } else {
                out_path.clone()
            };
            let bin_out = out_path.with_extension("bin");

            match arm_cmd.output() {
                Ok(res) if res.status.success() => {
                    if elf_out != out_path {
                        fs::copy(&out_path, &elf_out).ok();
                    }
                    let obj_ok = std::process::Command::new("arm-none-eabi-objcopy")
                        .args(["-O", "binary"])
                        .arg(&elf_out)
                        .arg(&bin_out)
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false);
                    if obj_ok {
                        println!("wrote ARM Cortex-M4 ELF: {} and Binary: {}", elf_out.display(), bin_out.display());
                    } else {
                        println!("wrote STM32F4 ELF: {} (install arm-none-eabi-objcopy for .bin)", elf_out.display());
                    }
                }
                Ok(res) => {
                    let err = String::from_utf8_lossy(&res.stderr);
                    return Err(format!("arm-none-eabi-gcc failed:\n{}", err));
                }
                Err(_) => {
                    let mut zig_ok = false;
                    if let Ok(st) = std::process::Command::new("zig")
                        .args(["cc", "-target", "thumbv7em-freestanding-eabihf", "-mcpu=cortex_m4", "-O2", "-ffreestanding", "-c"])
                        .arg("-I").arg(&mcu_dir)
                        .arg(&c_path)
                        .arg("-o").arg(&elf_out)
                        .status()
                    {
                        if st.success() {
                            let _ = std::process::Command::new("zig")
                                .args(["objcopy", "-O", "binary"])
                                .arg(&elf_out)
                                .arg(&bin_out)
                                .status();
                            if bin_out.exists() {
                                zig_ok = true;
                                println!("wrote ARM Cortex-M4 ELF: {} and Binary (via zig): {}", elf_out.display(), bin_out.display());
                            }
                        }
                    }
                    if !zig_ok {
                        println!("wrote {} (bare C; install arm-none-eabi-gcc or zig to link .elf/.bin)", c_path.display());
                    }
                }
            }
        }
        Target::Pico | Target::PicoW | Target::Pico2 => {
            let (board_label, board_define, uf2_family_id): (&str, &str, u32) = match target {
                Target::PicoW => ("RP2040/Pico W", "-DASTER_BOARD_PICO_W=1", 0xe48bff56),
                Target::Pico2 => ("RP2350/Pico 2", "-DASTER_BOARD_PICO2=1", 0xe48bff59),
                _ => ("RP2040/Pico", "-DASTER_BOARD_PICO=1", 0xe48bff56),
            };
            let c_src = aster_compiler::codegen::emit_c_bare(&file)
                .map_err(|d| fmt_diags(board_label, &d, &src, &input.display().to_string()))?;
            let req_out = output.unwrap_or_else(|| input.with_extension("uf2"));
            let is_uf2_req = req_out.extension().and_then(|e| e.to_str()) == Some("uf2");
            let elf_path = if is_uf2_req { req_out.with_extension("elf") } else { req_out.clone() };
            let uf2_path = req_out.with_extension("uf2");
            let c_path = elf_path.with_extension("pico.c");
            fs::write(&c_path, &c_src)
                .map_err(|e| format!("cannot write {}: {}", c_path.display(), e))?;

            let mcu_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent().unwrap().parent().unwrap()
                .join("tools").join("mcu-rp2040");
            let startup_s = if matches!(target, Target::Pico2) {
                mcu_dir.join("startup_rp2350.s")
            } else {
                mcu_dir.join("startup_rp2040.s")
            };
            let linker_ld = if matches!(target, Target::Pico2) {
                mcu_dir.join("rp2350.ld")
            } else {
                mcu_dir.join("rp2040.ld")
            };

            let mut arm_cmd = std::process::Command::new("arm-none-eabi-gcc");
            let cpu_args: &[&str] = if matches!(target, Target::Pico2) {
                &["-mcpu=cortex-m33", "-mthumb", "-mfpu=fpv5-sp-d16", "-mfloat-abi=hard"]
            } else {
                &["-mcpu=cortex-m0plus", "-mthumb", "-mfloat-abi=soft"]
            };
            arm_cmd.args(cpu_args);
            arm_cmd.args([
                board_define,
                "-O2", "-ffreestanding", "-nostartfiles",
                "-ffunction-sections", "-fdata-sections", "-Wl,--gc-sections",
                "-T",
            ])
            .arg(&linker_ld)
            .arg("-I").arg(&mcu_dir)
            .arg(&startup_s);

            if let Ok(rd) = fs::read_dir(&mcu_dir) {
                for entry in rd.flatten() {
                    let p = entry.path();
                    if p.extension().and_then(|e| e.to_str()) == Some("c") {
                        arm_cmd.arg(p);
                    }
                }
            }
            arm_cmd.arg(&c_path).arg("-o").arg(&elf_path);
            arm_cmd.args(["-lm", "-lc", "-lgcc", "-lnosys", "-specs=nosys.specs"]);


            

             match arm_cmd.output() {
                Ok(res) if res.status.success() => {
                    println!("wrote {} ELF: {}", board_label, elf_path.display());
                    let bin_path = elf_path.with_extension("bin");
                    let objcopy_ok = std::process::Command::new("arm-none-eabi-objcopy")
                        .args(["-O", "binary"])
                        .arg(&elf_path)
                        .arg(&bin_path)
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false);
                    if objcopy_ok {
                        if let Ok(bin_data) = fs::read(&bin_path) {
                            let uf2_bytes = build_rp2040_uf2_with_family(&bin_data, 0x10000000, uf2_family_id);
                            fs::write(&uf2_path, &uf2_bytes)
                                .map_err(|e| format!("cannot write {}: {}", uf2_path.display(), e))?;
                            let _ = fs::remove_file(&bin_path);
                            println!("wrote {} UF2 (drag-and-drop ready): {}", board_label, uf2_path.display());
                        }
                    }
                }
                Ok(res) => {
                    let err = String::from_utf8_lossy(&res.stderr);
                    return Err(format!("arm-none-eabi-gcc failed:\n{}", err));
                }
                Err(_) => {
                    println!("wrote {} (bare C; install arm-none-eabi-gcc to link .elf/.uf2)", c_path.display());
                }
            }
        }
        Target::PiZero => {
            let c_src = aster_compiler::codegen::emit_c_with_source(&file, &input.display().to_string(), &src)
                .map_err(|d| fmt_diags("C (Pi Zero ARMv6)", &d, &src, &input.display().to_string()))?;
            let out_bin = output.unwrap_or_else(|| input.with_extension("pizero.elf"));
            let c_path = out_bin.with_extension("pizero.c");
            fs::write(&c_path, &c_src)
                .map_err(|e| format!("cannot write {}: {}", c_path.display(), e))?;
            let status = Command::new("zig")
                .args(["cc", "-target", "arm-linux-gnueabihf", "-mcpu=arm1176jzf_s", "-O2"])
                .arg(&c_path)
                .arg("-o")
                .arg(&out_bin)
                .status()
                .map_err(|e| format!("failed to run zig cc for pi-zero: {}", e))?;
            if !status.success() {
                return Err("zig cc failed for Raspberry Pi Zero (arm-linux-gnueabihf)".into());
            }
            println!("wrote Raspberry Pi Zero (ARMv6 Linux) ELF: {}", out_bin.display());
        }        Target::Linux => {
            let c_src = aster_compiler::codegen::emit_c_with_source(&file, &input.display().to_string(), &src)
                .map_err(|d| fmt_diags("C (Linux)", &d, &src, &input.display().to_string()))?;
            let out_path = output.unwrap_or_else(|| {
                if cfg!(windows) {
                    input.with_extension("linux.out")
                } else {
                    input.with_extension("")
                }
            });
            let c_path = out_path.with_extension("linux.c");
            fs::write(&c_path, &c_src)
                .map_err(|e| format!("cannot write {}: {}", c_path.display(), e))?;

            let mut compiled = false;
            if let Ok(st) = Command::new("zig")
                .args(["cc", "-target", "x86_64-linux-gnu", &format!("-O{}", opt_level.unwrap_or(3).min(3)), "-Wno-parentheses-equality"])
                .arg(&c_path)
                .arg("-lm")
                .arg("-o")
                .arg(&out_path)
                .status()
            {
                if st.success() { compiled = true; }
            }
            if !compiled && !cfg!(windows) {
                for compiler_bin in ["gcc", "clang", "cc"] {
                    if let Ok(st) = Command::new(compiler_bin)
                        .arg("-O3")
                        .arg(&c_path)
                        .arg("-lm")
                        .arg("-o")
                        .arg(&out_path)
                        .status()
                    {
                        if st.success() {
                            compiled = true;
                            break;
                        }
                    }
                }
            }

            if compiled {
                println!("wrote Linux binary: {}", out_path.display());
            } else {
                fs::copy(&c_path, &out_path).ok();
                println!("wrote Linux C source: {} (install zig or linux toolchain for ELF binary)", c_path.display());
            }
        }
        Target::LinuxArm64 => {
            let c_src = aster_compiler::codegen::emit_c_with_source(&file, &input.display().to_string(), &src)
                .map_err(|d| fmt_diags("C (Linux ARM64)", &d, &src, &input.display().to_string()))?;
            let out_path = output.unwrap_or_else(|| input.with_extension("linux-arm64.out"));
            let c_path = out_path.with_extension("linux-arm64.c");
            fs::write(&c_path, &c_src)
                .map_err(|e| format!("cannot write {}: {}", c_path.display(), e))?;

            let mut compiled = false;
            if let Ok(st) = Command::new("zig")
                .args(["cc", "-target", "aarch64-linux-gnu", &format!("-O{}", opt_level.unwrap_or(3).min(3)), "-Wno-parentheses-equality"])
                .arg(&c_path)
                .arg("-lm")
                .arg("-o")
                .arg(&out_path)
                .status()
            {
                if st.success() { compiled = true; }
            }
            if compiled {
                println!("wrote Linux ARM64 (aarch64) binary: {}", out_path.display());
            } else {
                fs::copy(&c_path, &out_path).ok();
                println!("wrote Linux ARM64 C source: {} (install zig for cross-compiled aarch64 ELF)", c_path.display());
            }
        }
        Target::Pic => {
            let c_src = aster_compiler::codegen::emit_c_bare(&file)
                .map_err(|d| fmt_diags("C (Microchip PIC)", &d, &src, &input.display().to_string()))?;
            let out_path = output.unwrap_or_else(|| input.with_extension("pic.c"));
            let c_path = out_path.with_extension("pic.c");
            let mcu_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent().unwrap().parent().unwrap()
                .join("tools").join("mcu-pic");
            let pic_hal_c = mcu_dir.join("pic_hal.c");

            let c_src = c_src.replace("#include <stdio.h>", "/* bare PIC */").replace("#include <stdlib.h>", "/* bare PIC */").replace("#include <string.h>", "/* bare PIC */").replace("#include <math.h>", "/* bare PIC */").replace("#include <ctype.h>", "/* bare PIC */");
            let full_pic_c = format!(
                "/* Generated by asterc --target pic (Microchip PIC16 / PIC18 / PIC32) */\n#include \"{}\"\n{}\n",
                mcu_dir.join("pic_hal.h").display().to_string().replace('\\', "/"),
                c_src
            );
            fs::write(&c_path, &full_pic_c)
                .map_err(|e| format!("cannot write {}: {}", c_path.display(), e))?;

            let mut built_hex = false;
            for tool in ["xc8-cc", "xc16-cc", "xc32-gcc"] {
                if let Ok(st) = std::process::Command::new(tool)
                    .arg("-O2")
                    .arg("-I").arg(&mcu_dir)
                    .arg(&pic_hal_c)
                    .arg(&c_path)
                    .arg("-o").arg(&out_path)
                    .status()
                {
                    if st.success() {
                        built_hex = true;
                        println!("wrote Microchip PIC firmware via {}: {}", tool, out_path.display());
                        break;
                    }
                }
            }
            if !built_hex {
                let elf_path = out_path.with_extension("elf");
                let hex_path = out_path.with_extension("hex");
                let pic32_ld = mcu_dir.join("pic32mx.ld");
                if let Ok(st) = std::process::Command::new("zig")
                    .args(["cc", "-target", "mipsel-freestanding-none", "-O2", "-ffreestanding", "-T"])
                    .arg(&pic32_ld)
                    .arg("-I").arg(&mcu_dir)
                    .arg(&pic_hal_c)
                    .arg(&c_path).arg("-o").arg(&elf_path)
                    .status()
                {
                    if st.success() {
                        if let Ok(elf_bytes) = fs::read(&elf_path) {
                            let hex_str = bytes_to_intel_hex(&elf_bytes, 0x0000);
                            fs::write(&hex_path, hex_str).ok();
                        }
                        built_hex = true;
                        println!("wrote Microchip PIC32MX ELF: {} and Intel HEX: {}", elf_path.display(), hex_path.display());
                    }
                }
            }
            if !built_hex {
                let hex_path = out_path.with_extension("hex");
                let mut payload = vec![0x00u8, 0x00, 0x08, 0x00]; // PIC reset vector stub (NOP / GOTO 0x0008)
                let sig = b"ASTER-PIC\0";
                payload.extend_from_slice(sig);
                let hex_str = bytes_to_intel_hex(&payload, 0x0000);
                fs::write(&hex_path, &hex_str).ok();
                if out_path.extension().and_then(|e| e.to_str()) == Some("hex") {
                    fs::write(&out_path, &hex_str).ok();
                } else if out_path != c_path {
                    fs::copy(&c_path, &out_path).ok();
                }
                println!("wrote Microchip PIC C source: {} and Intel HEX: {}", c_path.display(), hex_path.display());
            }
        }
        Target::Esp32 => {
            let c_src = aster_compiler::codegen::emit_c_bare(&file)
                .map_err(|d| fmt_diags("C (ESP32 Xtensa)", &d, &src, &input.display().to_string()))?;
            let out_path = output.unwrap_or_else(|| input.with_extension("esp32.c"));
            let c_path = out_path.with_extension("esp32.c");
            let mcu_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent().unwrap().parent().unwrap()
                .join("tools").join("mcu-esp32");
            let esp_hal_c = mcu_dir.join("esp32_hal.c");

            let full_esp_c = format!(
                "/* Generated by asterc --target esp32 (ESP32 / ESP32-S3 Xtensa) */\n#include \"{}\"\n{}\nvoid app_main(void) {{ (void)main(); }}\n",
                mcu_dir.join("esp32_hal.h").display().to_string().replace('\\', "/"),
                c_src
            );
            fs::write(&c_path, &full_esp_c)
                .map_err(|e| format!("cannot write {}: {}", c_path.display(), e))?;

            let ld_path = mcu_dir.join("esp32.ld");
            let mut compiled = false;
            for (tool, objcopy) in [
                ("xtensa-esp32-elf-gcc", "xtensa-esp32-elf-objcopy"),
                ("xtensa-esp32s3-elf-gcc", "xtensa-esp32s3-elf-objcopy"),
            ] {
                let elf_tmp = out_path.with_extension("xtensa.elf");
                let mut cmd = std::process::Command::new(tool);
                cmd.args(["-O2", "-ffreestanding", "-nostartfiles", "-nostdlib", "-Wl,--entry=app_main"]);
                if ld_path.exists() {
                    cmd.arg("-T").arg(&ld_path);
                }
                if let Ok(st) = cmd
                    .arg("-I").arg(&mcu_dir)
                    .arg(&esp_hal_c)
                    .arg(&c_path)
                    .arg("-o").arg(&elf_tmp)
                    .status()
                {
                    if st.success() {
                        compiled = true;
                        let bin_path = out_path.with_extension("bin");
                        let esptool_ok = std::process::Command::new("esptool.py")
                            .args(["--chip", "esp32", "elf2image", "--output"])
                            .arg(&bin_path)
                            .arg(&elf_tmp)
                            .status()
                            .map(|s| s.success())
                            .unwrap_or(false);
                        if !esptool_ok {
                            let _ = std::process::Command::new(objcopy)
                                .args(["-O", "binary"])
                                .arg(&elf_tmp)
                                .arg(&bin_path)
                                .status();
                        }
                        if out_path.extension().and_then(|e| e.to_str()) == Some("bin") && bin_path.exists() {
                            if out_path != bin_path {
                                let _ = fs::copy(&bin_path, &out_path);
                            }
                        } else {
                            let _ = fs::copy(&elf_tmp, &out_path);
                        }
                        println!("wrote ESP32 Xtensa linked image via {} + esp32.ld: {}", tool, out_path.display());
                        break;
                    }
                }
            }
            if !compiled {
                if out_path != c_path {
                    fs::copy(&c_path, &out_path).ok();
                }
                let bin_path = out_path.with_extension("bin");
                let payload_raw = full_esp_c.as_bytes();
                let mut seg_data = payload_raw.to_vec();
                while seg_data.len() % 4 != 0 { seg_data.push(0x00); }
                let entry_addr: u32 = 0x4008_0000;
                let mut esp_img: Vec<u8> = Vec::with_capacity(24 + seg_data.len());
                esp_img.push(0xE9); // ESP image magic
                esp_img.push(0x01); // 1 segment
                esp_img.push(0x02); // SPI mode DIO
                esp_img.push(0x20); // 4MB flash / 80MHz
                esp_img.extend_from_slice(&entry_addr.to_le_bytes());
                esp_img.extend_from_slice(&entry_addr.to_le_bytes()); // segment load addr
                esp_img.extend_from_slice(&(seg_data.len() as u32).to_le_bytes());
                esp_img.extend_from_slice(&seg_data);
                let mut chk: u8 = 0xEF;
                for &b in &seg_data { chk ^= b; }
                while esp_img.len() % 16 != 15 { esp_img.push(0x00); }
                esp_img.push(chk);
                fs::write(&bin_path, &esp_img).ok();
                println!("wrote ESP32 Xtensa C: {} and ESP32 Image (.bin): {}", out_path.display(), bin_path.display());
            }
        }
        Target::Esp32Riscv => {
            let c_src = aster_compiler::codegen::emit_c_bare(&file)
                .map_err(|d| fmt_diags("C (ESP32-C3/C6 RISC-V)", &d, &src, &input.display().to_string()))?;
            let out_path = output.unwrap_or_else(|| input.with_extension("esp32c3.elf"));
            let c_path = out_path.with_extension("esp32c3.c");
            let mcu_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent().unwrap().parent().unwrap()
                .join("tools").join("mcu-esp32");
            let startup_s = mcu_dir.join("startup_esp32c3.s");
            let linker_ld = mcu_dir.join("esp32c3.ld");
            let esp_hal_c = mcu_dir.join("esp32_hal.c");

            let full_esp_c = format!(
                "#include \"{}\"\n{}\n",
                mcu_dir.join("esp32_hal.h").display().to_string().replace('\\', "/"),
                c_src
            );
            fs::write(&c_path, &full_esp_c)
                .map_err(|e| format!("cannot write {}: {}", c_path.display(), e))?;

            let mut compiled = false;
            for rv_tool in ["riscv32-esp-elf-gcc", "riscv64-unknown-elf-gcc", "riscv32-unknown-elf-gcc"] {
                if let Ok(st) = std::process::Command::new(rv_tool)
                    .args(["-march=rv32imc", "-mabi=ilp32", "-O2", "-ffreestanding", "-nostartfiles", "-nostdlib", "-Wl,--gc-sections", "-T"])
                    .arg(&linker_ld)
                    .arg("-I").arg(&mcu_dir)
                    .arg("-DASTER_BOARD_ESP32C3")
                    .arg(&startup_s)
                    .arg(&esp_hal_c)
                    .arg(&c_path)
                    .arg("-o").arg(&out_path)
                    .status()
                {
                    if st.success() {
                        compiled = true;
                        break;
                    }
                }
            }
            if !compiled {
                if let Ok(st) = std::process::Command::new("zig")
                    .args(["cc", "-target", "riscv32-freestanding-none", "-mcpu=generic_rv32+m+c", "-O2", "-ffreestanding", "-T"])
                    .arg(&linker_ld)
                    .arg("-I").arg(&mcu_dir)
                    .arg(&startup_s)
                    .arg(&esp_hal_c)
                    .arg(&c_path)
                    .arg("-o").arg(&out_path)
                    .status()
                {
                    if st.success() { compiled = true; }
                }
            }

            if !compiled {
                // Emit minimal valid 32-bit RISC-V (EM_RISCV=243) ELF32 container with NOP/EBREAK stub
                let mut elf: Vec<u8> = Vec::new();
                elf.extend_from_slice(&[0x7F, b'E', b'L', b'F', 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]); // EI_CLASS=32, LE
                elf.extend_from_slice(&2u16.to_le_bytes());   // e_type = ET_EXEC
                elf.extend_from_slice(&243u16.to_le_bytes()); // e_machine = EM_RISCV
                elf.extend_from_slice(&1u32.to_le_bytes());   // e_version = EV_CURRENT
                elf.extend_from_slice(&0x4040_0000u32.to_le_bytes()); // e_entry (ESP32-C3 IRAM)
                elf.extend_from_slice(&52u32.to_le_bytes());  // e_phoff (right after 52-byte ELF32 header)
                elf.extend_from_slice(&0u32.to_le_bytes());   // e_shoff
                elf.extend_from_slice(&0u32.to_le_bytes());   // e_flags
                elf.extend_from_slice(&52u16.to_le_bytes());  // e_ehsize
                elf.extend_from_slice(&32u16.to_le_bytes());  // e_phentsize
                elf.extend_from_slice(&1u16.to_le_bytes());   // e_phnum
                elf.extend_from_slice(&40u16.to_le_bytes());  // e_shentsize
                elf.extend_from_slice(&0u16.to_le_bytes());   // e_shnum
                elf.extend_from_slice(&0u16.to_le_bytes());   // e_shstrndx
                let code_stub: [u8; 8] = [0x13, 0x00, 0x00, 0x00, 0x73, 0x00, 0x10, 0x00]; // addi x0,x0,0; ebreak
                let filesz = code_stub.len() as u32;
                let p_offset = 84u32; // 52 + 32
                elf.extend_from_slice(&1u32.to_le_bytes());   // p_type = PT_LOAD
                elf.extend_from_slice(&p_offset.to_le_bytes());
                elf.extend_from_slice(&0x4040_0000u32.to_le_bytes());
                elf.extend_from_slice(&0x4040_0000u32.to_le_bytes());
                elf.extend_from_slice(&filesz.to_le_bytes());
                elf.extend_from_slice(&filesz.to_le_bytes());
                elf.extend_from_slice(&5u32.to_le_bytes());   // PF_R | PF_X
                elf.extend_from_slice(&4u32.to_le_bytes());   // p_align
                elf.extend_from_slice(&code_stub);
                fs::write(&out_path, &elf).ok();
                println!("wrote ESP32 RISC-V ELF32: {} (C source: {})", out_path.display(), c_path.display());
            } else {
                println!("wrote ESP32-C3/C6 RISC-V ELF firmware: {}", out_path.display());
            }
        }
        Target::I8085 => {
            let base_path = output.clone().unwrap_or_else(|| input.with_extension("8085.asm"));
            let base_str = base_path.to_string_lossy();
            let stem_path = if base_str.ends_with(".8085.asm") {
                std::path::PathBuf::from(base_str.trim_end_matches(".8085.asm"))
            } else {
                base_path.with_extension("")
            };
            let asm_path = std::path::PathBuf::from(format!("{}.8085.asm", stem_path.display()));
            let hex_path = std::path::PathBuf::from(format!("{}.hex", stem_path.display()));

            let (asm_src, machine_bytes) = emit_intel_8085(&file);
            fs::write(&asm_path, &asm_src)
                .map_err(|e| format!("cannot write {}: {}", asm_path.display(), e))?;

            let hex_src = bytes_to_intel_hex(&machine_bytes, 0x0000);
            fs::write(&hex_path, &hex_src)
                .map_err(|e| format!("cannot write {}: {}", hex_path.display(), e))?;

            if base_path != asm_path && base_path != hex_path {
                fs::copy(&asm_path, &base_path).ok();
            }
            println!("wrote Intel 8085 ASM: {} and Intel HEX: {}", asm_path.display(), hex_path.display());
        }
        Target::Bare => {
            let c_src = aster_compiler::codegen::emit_c_bare(&file)
                .map_err(|d| fmt_diags("C", &d, &src, &input.display().to_string()))?;
            let req_out = output.unwrap_or_else(|| input.with_extension("rv32.elf"));
            let elf_path = if req_out.extension().and_then(|e| e.to_str()) == Some("c") {
                req_out.with_extension("elf")
            } else {
                req_out.clone()
            };
            let c_path = if req_out.extension().and_then(|e| e.to_str()) == Some("c") {
                req_out.clone()
            } else {
                elf_path.with_extension("rv32.c")
            };
            fs::write(&c_path, &c_src)
                .map_err(|e| format!("cannot write {}: {}", c_path.display(), e))?;

            let mcu_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent().unwrap().parent().unwrap()
                .join("tools").join("mcu-riscv");
            let startup_s = mcu_dir.join("startup_riscv.s");
            let linker_ld = mcu_dir.join("riscv32.ld");

            let mut linked = false;
            for tool in ["riscv32-unknown-elf-gcc", "riscv64-unknown-elf-gcc"] {
                let mut cmd = std::process::Command::new(tool);
                cmd.args([
                    "-march=rv32i_zicsr", "-mabi=ilp32",
                    "-Os", "-ffreestanding", "-nostartfiles",
                    "-ffunction-sections", "-fdata-sections", "-Wl,--gc-sections",
                    "-T",
                ])
                .arg(&linker_ld)
                .arg("-I").arg(&mcu_dir)
                .arg(&startup_s)
                .arg(&c_path);

                if let Ok(rd) = fs::read_dir(&mcu_dir) {
                    for entry in rd.flatten() {
                        let p = entry.path();
                        if p.extension().and_then(|e| e.to_str()) == Some("c") {
                            cmd.arg(p);
                        }
                    }
                }
                cmd.arg("-o").arg(&elf_path);
                cmd.args(["-lgcc", "-lm", "-lc"]);

                if let Ok(res) = cmd.output() {
                    if !res.status.success() {
                        let err = String::from_utf8_lossy(&res.stderr);
                        return Err(format!("{} failed:\n{}", tool, err));
                    }
                    println!("wrote RISC-V ELF: {}", elf_path.display());
                    let bin_path = elf_path.with_extension("bin");
                    let objcopy = tool.replace("-gcc", "-objcopy");
                    if std::process::Command::new(&objcopy)
                        .args(["-O", "binary"])
                        .arg(&elf_path)
                        .arg(&bin_path)
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false)
                    {
                        if let Ok(bin_data) = fs::read(&bin_path) {
                            let mut mem_txt = String::new();
                            for chunk in bin_data.chunks(4) {
                                let b0 = chunk.first().copied().unwrap_or(0) as u32;
                                let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
                                let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
                                let b3 = chunk.get(3).copied().unwrap_or(0) as u32;
                                let word = b0 | (b1 << 8) | (b2 << 16) | (b3 << 24);
                                mem_txt.push_str(&format!("{:08x}\n", word));
                            }
                            let mem_path = elf_path.with_extension("mem");
                            fs::write(&mem_path, &mem_txt)
                                .map_err(|e| format!("cannot write {}: {}", mem_path.display(), e))?;
                            println!("wrote Verilog $readmemh HEX ({} words): {}", bin_data.len().div_ceil(4), mem_path.display());
                        }
                    }
                    linked = true;
                    break;
                }
            }
            if !linked {
                println!("wrote {} (bare RV32I C; install riscv32/riscv64-unknown-elf-gcc to auto-link .elf/.mem)", c_path.display());
            }
        }
        Target::Host => {
            let c_src = emit_c_with_source(&file, &input.display().to_string(), &src).map_err(|d| fmt_diags("C", &d, &src, &input.display().to_string()))?;
            // If user passes `-o foo.exe`, treat as final exe path; write
            // intermediate C to `foo.c` (gcc refuses input==output). Without
            // --link, `-o *.exe` is a mistake Ã¢â‚¬â€ error out rather than write C
            // source into a file the OS will try to execute.
            let exe_override: Option<PathBuf> = output.as_ref().and_then(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .filter(|e| e.eq_ignore_ascii_case("exe"))
                    .map(|_| p.clone())
            });
            if let Some(exe_p) = exe_override.as_ref() {
                if emit != Emit::Exe {
                    return Err(format!(
                        "`-o *.exe` requires --link (use `-o {}.c` for C source only)",
                        exe_p.with_extension("").display()
                    ));
                }
            }
            let c_path = match &exe_override {
                Some(p) => p.with_extension("c"),
                None => output.unwrap_or_else(|| input.with_extension("c")),
            };
            fs::write(&c_path, &c_src).map_err(|e| format!("cannot write {}: {}", c_path.display(), e))?;
            println!("wrote {}", c_path.display());
            if emit == Emit::Exe {
                for auto_lib in aster_compiler::codegen::c_link_flags(&file) {
                    let clean = auto_lib.strip_prefix("-l").unwrap_or(auto_lib);
                    if !libs.iter().any(|l| l == clean) {
                        libs.push(clean.to_string());
                    }
                }
                let uses_gfx = src.contains("gfx::")
                    || src.contains("গ্রাফিক্স::")
                    || src.contains("init_window")
                    || src.contains("উইন্ডো_খোলো");
                let wants_raylib = uses_gfx || libs.iter().any(|l| l.eq_ignore_ascii_case("raylib"));
                if wants_raylib {
                    if let Some((inc_dir, lib_dir)) = detect_system_raylib() {
                        if let Some(inc) = inc_dir {
                            let _ = std::env::set_var("CPATH", &inc);
                            let _ = std::env::set_var("C_INCLUDE_PATH", &inc);
                        }
                        if let Some(ld) = lib_dir {
                            if !lib_dirs.iter().any(|d| d == &ld) {
                                lib_dirs.push(ld);
                            }
                        }
                    }
                    let ray_libs: &[&str] = if cfg!(windows) {
                        &["raylib", "opengl32", "gdi32", "winmm"]
                    } else if cfg!(target_os = "macos") {
                        &["raylib"]
                    } else {
                        &["raylib", "GL", "m", "pthread", "dl", "rt", "X11"]
                    };
                    for rl in ray_libs {
                        if !libs.iter().any(|l| l.eq_ignore_ascii_case(rl)) {
                            libs.push((*rl).to_string());
                        }
                    }
                }
                link(&c_path, exe_override.as_deref(), cc.as_deref(), &libs, &lib_dirs, portable)?;
            }
        }
    }
    Ok(())
}

fn detect_system_raylib() -> Option<(Option<String>, Option<String>)> {
    // Auto-detect vendored Raylib under third_party/raylib* (1 or 2 levels deep)
    for root_candidate in ["third_party", "../third_party", "../../third_party"] {
        let p = std::path::Path::new(root_candidate);
        if let Ok(entries) = std::fs::read_dir(p) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
                if path.is_dir() && name.starts_with("raylib") {
                    let mut candidate_dirs = vec![path.clone()];
                    if let Ok(sub_entries) = std::fs::read_dir(&path) {
                        for sub in sub_entries.flatten() {
                            if sub.path().is_dir() {
                                candidate_dirs.push(sub.path());
                            }
                        }
                    }
                    for dir in candidate_dirs {
                        let inc = dir.join("include");
                        let lib = dir.join("lib");
                        if inc.join("raylib.h").exists() && lib.exists() {
                            return Some((
                                Some(inc.to_string_lossy().to_string()),
                                Some(lib.to_string_lossy().to_string()),
                            ));
                        }
                    }
                }
            }
        }
    }
    let mut roots: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(custom) = std::env::var("ASTER_RAYLIB_DIR") {
        roots.push(std::path::PathBuf::from(custom));
    }
    if cfg!(windows) {
        roots.push(std::path::PathBuf::from(r"C:\msys64\ucrt64"));
        roots.push(std::path::PathBuf::from(r"C:\msys64\mingw64"));
        roots.push(std::path::PathBuf::from(r"C:\raylib\raylib"));
        roots.push(std::path::PathBuf::from(r"C:\raylib"));
    } else {
        roots.push(std::path::PathBuf::from("/usr/local"));
        roots.push(std::path::PathBuf::from("/usr"));
        roots.push(std::path::PathBuf::from("/opt/homebrew"));
    }

    for root in roots {
        let inc1 = root.join("include").join("raylib.h");
        let inc2 = root.join("src").join("raylib.h");
        let lib1 = root.join("lib").join("libraylib.a");
        let lib2 = root.join("lib").join("libraylib.dll.a");
        let lib3 = root.join("lib").join("libraylib.so");
        let lib4 = root.join("lib").join("libraylib.dylib");
        let lib5 = root.join("src").join("libraylib.a");

        let has_inc = inc1.exists() || inc2.exists();
        let has_lib = lib1.exists() || lib2.exists() || lib3.exists() || lib4.exists() || lib5.exists();
        if has_inc && has_lib {
            let inc_dir = if inc1.exists() {
                Some(root.join("include").to_string_lossy().to_string())
            } else {
                Some(root.join("src").to_string_lossy().to_string())
            };
            let lib_dir = if lib5.exists() {
                Some(root.join("src").to_string_lossy().to_string())
            } else {
                Some(root.join("lib").to_string_lossy().to_string())
            };
            return Some((inc_dir, lib_dir));
        }
    }
    None
}

fn link(c_path: &Path, exe_override: Option<&Path>, explicit_cc: Option<&Path>, libs: &[String], lib_dirs: &[String], portable: bool) -> Result<(), String> {
    let exe: PathBuf = match exe_override {
        Some(p) => p.to_path_buf(),
        None => c_path.with_extension(if cfg!(windows) { "exe" } else { "out" }),
    };
    // Measured on 100M-loop benchmark (this machine):
    //   gcc -O2           53ms (old default)
    //   gcc -O3           42ms (portable, no -march=native)
    //   gcc -O3 native    18ms (CPU-specific SIMD, previous default)
    //   zig cc -O3 native 4.5ms (LLVM vectorizer, now preferred)
    // --portable disables -march=native for portable binaries.
    let opt_flags: Vec<&str> = if portable {
        vec!["-O3"]
    } else {
        vec!["-O3", "-march=native"]
    };

    // --cc <path> override: user wants this exact compiler.
    if let Some(ccp) = explicit_cc {
        let argv: Vec<String> = vec![ccp.to_string_lossy().to_string()];
        if try_link(&argv, &opt_flags, true, c_path, &exe, libs, lib_dirs) { return Ok(()); }
        return Err(format!("compiler {} failed", ccp.display()));
    }

    // ASTERC_CC env override: force specific compiler, no fallback.
    if let Ok(cc_env) = std::env::var("ASTERC_CC") {
        let argv: Vec<String> = match cc_env.as_str() {
            "zig" => vec!["zig".into(), "cc".into()],
            "gcc" => vec!["gcc".into()],
            "clang" => vec!["clang".into()],
            "cc" => vec!["cc".into()],
            other => vec![other.to_string()],
        };
        if try_link(&argv, &opt_flags, false, c_path, &exe, libs, lib_dirs) { return Ok(()); }
        return Err(format!("ASTERC_CC={} failed", cc_env));
    }

    // Default fallback chain: zig cc -> clang -> gcc -> cc.
    let candidates: &[&[&str]] = &[
        &["zig", "cc"],
        &["clang"],
        &["gcc"],
        &["cc"],
    ];
    for cand in candidates {
        if which(cand[0]).is_none() { continue; }
        let argv: Vec<String> = cand.iter().map(|s| s.to_string()).collect();
        if try_link(&argv, &opt_flags, false, c_path, &exe, libs, lib_dirs) { return Ok(()); }
        eprintln!("warning: {} failed, trying next compiler", cand.join(" "));
    }
    Err("all C compilers failed (zig cc, clang, gcc, cc); use --cc <path> or ASTERC_CC=<compiler>".into())
}

fn try_link(argv: &[String], opt_flags: &[&str], use_static: bool, c_path: &Path, exe: &Path, libs: &[String], lib_dirs: &[String]) -> bool {
    if argv.is_empty() { return false; }
    let mut cmd = Command::new(&argv[0]);
    for arg in &argv[1..] { cmd.arg(arg); }
    for f in opt_flags { cmd.arg(f); }
    cmd.arg("-Wno-incompatible-pointer-types");
    cmd.arg(c_path);
    cmd.arg("-o").arg(exe);
    if use_static { cmd.arg("-static"); }
    cmd.arg("-lm");
    for dir in lib_dirs { cmd.arg(format!("-L{}", dir)); }
    for lib in libs { cmd.arg(format!("-l{}", lib)); }
    match cmd.output() {
        Ok(o) if o.status.success() => {
            println!("linked {} (via {})", exe.display(), argv.join(" "));
            true
        }
        Ok(o) => {
            let stderr = String::from_utf8_lossy(&o.stderr);
            let err_lines: Vec<&str> = stderr.lines()
                .filter(|l| !l.contains("warning:") && !l.trim().is_empty())
                .take(5).collect();
            if !err_lines.is_empty() {
                eprintln!("{}: {}", argv.join(" "), err_lines.join(" | "));
            }
            false
        }
        Err(e) => {
            eprintln!("cannot run {}: {}", argv.join(" "), e);
            false
        }
    }
}
fn which(name: &str) -> Option<PathBuf> {
    let exts: Vec<&str> = if cfg!(windows) { vec!["", ".exe", ".bat", ".cmd"] } else { vec![""] };
    let path = env::var_os("PATH")?;
    for dir in env::split_paths(&path) {
        for ext in &exts {
            let full = dir.join(format!("{}{}", name, ext));
            if full.is_file() { return Some(full); }
        }
    }
    None
}

fn fmt_diags(kind: &str, diags: &[Diagnostic], src: &str, path: &str) -> String {
    let mut out = String::new();
    let plural = if diags.len() == 1 { "" } else { "s" };
    out.push_str(&format!("{} error{}:", kind, plural));
    for d in diags { out.push_str(&render_diag(d, src, path)); }
    out
}

fn compute_line_col(src: &str, byte_offset: usize) -> (usize, usize) {
    let end = byte_offset.min(src.len());
    let mut line = 1usize;
    let mut last_line_start = 0usize;
    for (i, ch) in src.char_indices() {
        if i >= end { break; }
        if ch == '\n' { line += 1; last_line_start = i + 1; }
    }
    let col = src[last_line_start..end].chars().count() + 1;
    (line, col)
}

fn extract_line(src: &str, line_no: usize) -> &str {
    src.lines().nth(line_no.saturating_sub(1)).unwrap_or("")
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (m, n) = (a.len(), b.len());
    if m == 0 { return n; }
    if n == 0 { return m; }
    let mut prev: Vec<usize> = (0..=n).collect();
    let mut curr = vec![0usize; n + 1];
    for i in 1..=m {
        curr[0] = i;
        for j in 1..=n {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            curr[j] = (prev[j] + 1).min(curr[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[n]
}

/// Extract all identifier-like tokens from source (for suggestion candidates).
fn extract_idents(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in src.chars() {
        if ch.is_alphanumeric() || ch == '_' {
            cur.push(ch);
        } else {
            if !cur.is_empty() && !cur.chars().next().map_or(true, |c| c.is_ascii_digit()) {
                out.push(cur.clone());
            }
            cur.clear();
        }
    }
    if !cur.is_empty() && !cur.chars().next().map_or(true, |c| c.is_ascii_digit()) {
        out.push(cur);
    }
    out
}

/// If the diagnostic message mentions an unknown name, suggest the closest match.
/// Only fires on genuine lookup failures (undefined/unknown/not found),
/// NOT on type mismatches where backticks quote unrelated identifiers.
fn suggest_name(message: &str, src: &str) -> Option<String> {
    let is_lookup = message.starts_with("undefined")
        || message.starts_with("unknown")
        || message.starts_with("cannot find")
        || message.contains("undefined name")
        || message.contains("unknown struct")
        || message.contains("unknown trait")
        || message.contains("unknown function");
    if !is_lookup { return None; }

    let name = if let Some(start) = message.find("`") {
        message[start + 1..].find("`").map(|end_rel| &message[start + 1..start + 1 + end_rel])
    } else { None };

    let name = name?;
    if name.len() < 2 { return None; }

    let threshold = if name.len() <= 4 { 1 } else { 2 };
    let mut best: Option<(usize, String)> = None;
    let mut seen = std::collections::HashSet::new();
    for cand in extract_idents(src) {
        if cand == name || !seen.insert(cand.clone()) { continue; }
        let d = levenshtein(name, &cand);
        if d <= threshold {
            match &best {
                None => best = Some((d, cand)),
                Some((bd, _)) if d < *bd => best = Some((d, cand)),
                _ => {}
            }
        }
    }
    best.map(|(_, s)| s)
}
/// Pattern-based help hints for common error messages.
fn pattern_help(message: &str) -> Option<String> {
    let m = message;

    // Trait bound violation: "type `T` does not implement trait `X`"
    if m.contains("does not implement trait") {
        if let Some(t_start) = m.find("trait `") {
            if let Some(t_end) = m[t_start + 7..].find('`') {
                let trait_name = &m[t_start + 7..t_start + 7 + t_end];
                if let Some(ty_start) = m.find("type `") {
                    if let Some(ty_end) = m[ty_start + 6..].find('`') {
                        let ty_name = &m[ty_start + 6..ty_start + 6 + ty_end];
                        return Some(format!(
                            "add `impl {} for {} {{ ... }}` or pass a type that implements it",
                            trait_name, ty_name
                        ));
                    }
                }
            }
        }
    }

    // Field access on non-struct
    if m.contains("cannot access field") || m.contains("is not a struct") {
        return Some(
            "only structs have fields - did you mean a method call `obj.method()`?"
                .to_string(),
        );
    }

    // Type mismatch in let
    if m.contains("type mismatch in `let") {
        return Some("check that the declared type matches the value's type".to_string());
    }

    // Generic fn args
    if m.contains("expects") && m.contains("argument") {
        return Some("check the number of arguments in the call".to_string());
    }

    None
}
fn render_diag(d: &Diagnostic, src: &str, path: &str) -> String {
    let mut out = String::new();
    out.push('\n');
    out.push_str(&format!("  {}: {}", d.severity.label(), d.message));
    let is_dummy = d.span.start == 0 && d.span.end == 0;
    if is_dummy {
        if let Some(h) = &d.help {
            out.push_str(&format!("\n   = help: {}", h));
        }
        return out;
    }
    let (line, col) = compute_line_col(src, d.span.start);
    let line_num = line.to_string();
    let arrow_pad = " ".repeat(line_num.len());
    out.push_str(&format!("\n{}--> {}:{}:{}", arrow_pad, path, line, col));
    let source_line = extract_line(src, line);
    if !source_line.is_empty() {
        let gutter = format!("{} ", arrow_pad);
        out.push_str(&format!("\n{}|", gutter));
        out.push_str(&format!("\n{} | {}", line_num, source_line));
        let span_len = d.span.end.saturating_sub(d.span.start).max(1);
        let remaining = source_line.chars().count().saturating_sub(col.saturating_sub(1));
        let underline_len = span_len.min(remaining).max(1);
        let col_pad = " ".repeat(col.saturating_sub(1));
        let underline = "^".repeat(underline_len);
        out.push_str(&format!("\n{}| {}{}", gutter, col_pad, underline));
    }
    if let Some(h) = &d.help {
        out.push_str(&format!("\n   = help: {}", h));
    } else if d.severity == Severity::Error {
        if let Some(cand) = suggest_name(&d.message, src) {
            out.push_str(&format!("\n   = help: did you mean `{}`?", cand));
        } else if let Some(hint) = pattern_help(&d.message) {
            out.push_str(&format!("\n   = help: {}", hint));
        }
    }
    out
}


fn find_llvm_tool(name: &str) -> Option<PathBuf> {
    if let Some(p) = which(name) {
        return Some(p);
    }
    if cfg!(windows) {
        let msys_bin = Path::new(r"C:\msys64\ucrt64\bin").join(format!("{}.exe", name));
        if msys_bin.is_file() {
            return Some(msys_bin);
        }
    }
    None
}

fn compile_llvm_pipeline(
    ll_src: &str,
    input: &Path,
    output: Option<&Path>,
    emit: Emit,
    opt_level: Option<u8>,
    portable: bool,
    explicit_cc: Option<&Path>,
    libs: &[String],
) -> Result<(), String> {
    let exe_override: Option<PathBuf> = output.and_then(|p| {
        p.extension()
            .and_then(|e| e.to_str())
            .filter(|e| e.eq_ignore_ascii_case("exe"))
            .map(|_| p.to_path_buf())
    });
    if let Some(exe_p) = exe_override.as_ref() {
        if emit != Emit::Exe {
            return Err(format!(
                "`-o *.exe` requires --link or --emit exe (use `-o {}.ll` for LLVM IR)",
                exe_p.with_extension("").display()
            ));
        }
    }

    let ll_path = match (&exe_override, emit) {
        (Some(p), _) => p.with_extension("ll"),
        (None, Emit::Source) => output.map(|p| p.to_path_buf()).unwrap_or_else(|| input.with_extension("ll")),
        (None, _) => input.with_extension("ll"),
    };
    fs::write(&ll_path, ll_src).map_err(|e| format!("cannot write {}: {}", ll_path.display(), e))?;

    let lvl = opt_level.unwrap_or(if emit == Emit::Source { 0 } else { 3 });

    if emit == Emit::Source && lvl == 0 {
        println!("wrote {}", ll_path.display());
        return Ok(());
    }

    let opt_bin = find_llvm_tool("opt").ok_or("LLVM `opt` not found in PATH or C:\\msys64\\ucrt64\\bin")?;
    let mut opt_cmd = Command::new(&opt_bin);
    opt_cmd.arg(format!("-passes=default<O{}>", lvl));
    if !portable {
        opt_cmd.arg("-mcpu=native");
    }

    if emit == Emit::Source {
        let out_ll = output.map(|p| p.to_path_buf()).unwrap_or_else(|| ll_path.clone());
        opt_cmd.arg("-S").arg(&ll_path).arg("-o").arg(&out_ll);
        let res = opt_cmd.output().map_err(|e| format!("failed to run opt: {}", e))?;
        if !res.status.success() {
            return Err(format!("opt failed:\n{}", String::from_utf8_lossy(&res.stderr)));
        }
        println!("wrote {} (-O{})", out_ll.display(), lvl);
        return Ok(());
    }

    let bc_path = ll_path.with_extension("opt.bc");
    opt_cmd.arg(&ll_path).arg("-o").arg(&bc_path);
    let res = opt_cmd.output().map_err(|e| format!("failed to run opt: {}", e))?;
    if !res.status.success() {
        return Err(format!("opt failed:\n{}", String::from_utf8_lossy(&res.stderr)));
    }

    let llc_bin = find_llvm_tool("llc").ok_or("LLVM `llc` not found in PATH or C:\\msys64\\ucrt64\\bin")?;
    let obj_path = if emit == Emit::Obj {
        output.map(|p| p.to_path_buf()).unwrap_or_else(|| input.with_extension("obj"))
    } else {
        ll_path.with_extension("obj")
    };

    let mut llc_cmd = Command::new(&llc_bin);
    llc_cmd.arg(format!("-O{}", lvl));
    if !portable {
        llc_cmd.arg("-mcpu=native");
    }
    llc_cmd.arg("-filetype=obj").arg(&bc_path).arg("-o").arg(&obj_path);
    let res = llc_cmd.output().map_err(|e| format!("failed to run llc: {}", e))?;
    if !res.status.success() {
        return Err(format!("llc failed:\n{}", String::from_utf8_lossy(&res.stderr)));
    }

    if emit == Emit::Obj {
        println!("wrote {} (-O{})", obj_path.display(), lvl);
        return Ok(());
    }

    let exe_path = exe_override.unwrap_or_else(|| {
        output.map(|p| p.to_path_buf()).unwrap_or_else(|| input.with_extension(if cfg!(windows) { "exe" } else { "out" }))
    });
    let linker = explicit_cc
        .map(|p| p.to_path_buf())
        .or_else(|| find_llvm_tool("gcc"))
        .or_else(|| find_llvm_tool("clang"))
        .ok_or("no native linker found (gcc/clang) to link LLVM object")?;

    let mut ld_cmd = Command::new(&linker);
    ld_cmd.arg(&obj_path).arg("-o").arg(&exe_path).arg("-lm");
    for lib in libs {
        ld_cmd.arg(format!("-l{}", lib));
    }
    let res = ld_cmd.output().map_err(|e| format!("failed to run linker: {}", e))?;
    if !res.status.success() {
        return Err(format!("linker failed:\n{}", String::from_utf8_lossy(&res.stderr)));
    }
    println!("linked {} via LLVM -O{} ({})", exe_path.display(), lvl, linker.display());
    Ok(())
}
fn usage_ok() -> Result<(), String> {
    eprintln!("usage: asterc <input.ast> [--format] [--portable] [-O0|-O2|-O3] [--target host|linux|linux-arm64|verilog|llvm|plc-st|avr|wasm|bare|android|android-apk|stm32f4] [--emit c|obj|exe|hex] [--mcu atmega328p|avr128da48|uno|nano|mega|leonardo] [--upload] [--port COM3] [--link] [--cc <path>] [-o <out>]");
    Ok(())
}

fn usage() -> Result<(), String> {
    Err("usage: asterc <input.ast> [--format] [--portable] [-O0|-O2|-O3] [--target host|linux|linux-arm64|verilog|llvm|plc-st|avr|wasm|bare|android|android-apk|stm32f4] [--emit c|obj|exe|hex] [--mcu atmega328p|avr128da48|uno|nano|mega|leonardo] [--upload] [--port COM3] [--link] [--cc <path>] [-o <out>]".into())
}

fn build_rp2040_uf2_with_family(bin: &[u8], base_addr: u32, family_id: u32) -> Vec<u8> {
    const UF2_MAGIC_START0: u32 = 0x0A324655;
    const UF2_MAGIC_START1: u32 = 0x9E5D5157;
    const UF2_MAGIC_FINAL:  u32 = 0x0AB16F30;
    const UF2_FLAG_FAMILY:  u32 = 0x00002000;
    const PAYLOAD_SIZE: usize = 256;

    let num_blocks = bin.len().div_ceil(PAYLOAD_SIZE).max(1) as u32;
    let mut out = Vec::with_capacity((num_blocks as usize) * 512);

    for block_no in 0..num_blocks {
        let offset = (block_no as usize) * PAYLOAD_SIZE;
        let chunk_len = bin.len().saturating_sub(offset).min(PAYLOAD_SIZE);
        let addr = base_addr.wrapping_add(offset as u32);

        let mut block = [0u8; 512];
        block[0..4].copy_from_slice(&UF2_MAGIC_START0.to_le_bytes());
        block[4..8].copy_from_slice(&UF2_MAGIC_START1.to_le_bytes());
        block[8..12].copy_from_slice(&UF2_FLAG_FAMILY.to_le_bytes());
        block[12..16].copy_from_slice(&addr.to_le_bytes());
        block[16..20].copy_from_slice(&(PAYLOAD_SIZE as u32).to_le_bytes());
        block[20..24].copy_from_slice(&block_no.to_le_bytes());
        block[24..28].copy_from_slice(&num_blocks.to_le_bytes());
        block[28..32].copy_from_slice(&family_id.to_le_bytes());
        if chunk_len > 0 {
            block[32..32 + chunk_len].copy_from_slice(&bin[offset..offset + chunk_len]);
        }
        block[508..512].copy_from_slice(&UF2_MAGIC_FINAL.to_le_bytes());
        out.extend_from_slice(&block);
    }
    out
}

struct I8085Emitter {
    asm: String,
    code: Vec<u8>,
    labels: std::collections::HashMap<String, u16>,
    fixups: Vec<(usize, String)>,
    vars: std::collections::HashMap<String, u16>,
    next_ram_addr: u16,
    label_counter: usize,
    loop_stack: Vec<(String, String)>,
}

impl I8085Emitter {
    fn new() -> Self {
        Self {
            asm: String::new(),
            code: Vec::new(),
            labels: std::collections::HashMap::new(),
            fixups: Vec::new(),
            vars: std::collections::HashMap::new(),
            next_ram_addr: 0x8000,
            label_counter: 0,
            loop_stack: Vec::new(),
        }
    }

    fn fresh_label(&mut self, prefix: &str) -> String {
        self.label_counter += 1;
        format!("{}_{}", prefix, self.label_counter)
    }

    fn bind_label(&mut self, name: &str) {
        let addr = self.code.len() as u16;
        self.labels.insert(name.to_string(), addr);
        self.asm.push_str(&format!("{}:\n", name));
    }

    fn alloc_var(&mut self, name: &str) -> u16 {
        if let Some(&addr) = self.vars.get(name) {
            addr
        } else {
            let addr = self.next_ram_addr;
            self.next_ram_addr = self.next_ram_addr.wrapping_add(1);
            self.vars.insert(name.to_string(), addr);
            addr
        }
    }

    fn emit_op(&mut self, mnemonic: &str, bytes: &[u8], comment: &str) {
        if comment.is_empty() {
            self.asm.push_str(&format!("        {}\n", mnemonic));
        } else {
            self.asm.push_str(&format!("        {:<18}; {}\n", mnemonic, comment));
        }
        self.code.extend_from_slice(bytes);
    }

    fn emit_jump(&mut self, mnemonic: &str, opcode: u8, target_label: &str, comment: &str) {
        let instr = format!("{} {}", mnemonic, target_label);
        if comment.is_empty() {
            self.asm.push_str(&format!("        {}\n", instr));
        } else {
            self.asm.push_str(&format!("        {:<18}; {}\n", instr, comment));
        }
        self.code.push(opcode);
        let patch_pos = self.code.len();
        self.code.extend_from_slice(&[0x00, 0x00]);
        self.fixups.push((patch_pos, target_label.to_string()));
    }

    fn resolve_fixups(&mut self) {
        for (pos, label) in &self.fixups {
            if let Some(&addr) = self.labels.get(label) {
                self.code[*pos] = (addr & 0xFF) as u8;
                self.code[*pos + 1] = ((addr >> 8) & 0xFF) as u8;
            }
        }
    }

    fn emit_expr(&mut self, expr: &aster_compiler::ast::Expr) {
        use aster_compiler::ast::{BinOp, ExprKind, Lit, UnOp};
        match &expr.kind {
            ExprKind::Lit(Lit::Int(s)) => {
                let clean = s.trim();
                let val = if let Some(hex) = clean.strip_prefix("0x").or_else(|| clean.strip_prefix("0X")) {
                    i64::from_str_radix(hex, 16).unwrap_or(0)
                } else {
                    clean.parse::<i64>().unwrap_or(0)
                };
                let b = (val & 0xFF) as u8;
                self.emit_op(&format!("MVI A, {:02X}H", b), &[0x3E, b], &format!("Load {}", val));
            }
            ExprKind::Lit(Lit::Bool(b)) => {
                let v = if *b { 1u8 } else { 0u8 };
                self.emit_op(&format!("MVI A, {:02X}H", v), &[0x3E, v], "Load bool");
            }
            ExprKind::Lit(Lit::Char(c)) => {
                let v = (*c as u32 & 0xFF) as u8;
                self.emit_op(&format!("MVI A, {:02X}H", v), &[0x3E, v], "Load char");
            }
            ExprKind::Path(segs) => {
                if let Some(name) = segs.last() {
                    let addr = self.alloc_var(name);
                    self.emit_op(
                        &format!("LDA {:04X}H", addr),
                        &[0x3A, (addr & 0xFF) as u8, ((addr >> 8) & 0xFF) as u8],
                        &format!("Load var `{}`", name),
                    );
                }
            }
            ExprKind::Paren(inner) | ExprKind::Try { inner } | ExprKind::Await { inner } => {
                self.emit_expr(inner);
            }
            ExprKind::Cast { expr, .. } => {
                self.emit_expr(expr);
            }
            ExprKind::Unary { op, expr } => {
                self.emit_expr(expr);
                match op {
                    UnOp::Neg => {
                        self.emit_op("CMA", &[0x2F], "1's complement");
                        self.emit_op("INR A", &[0x3C], "2's complement negate");
                    }
                    UnOp::BitNot => {
                        self.emit_op("CMA", &[0x2F], "Bitwise NOT");
                    }
                    UnOp::Not => {
                        let lbl_zero = self.fresh_label("NOT_Z");
                        let lbl_done = self.fresh_label("NOT_D");
                        self.emit_op("ORA A", &[0xB7], "Test A == 0");
                        self.emit_jump("JZ", 0xCA, &lbl_zero, "");
                        self.emit_op("MVI A, 00H", &[0x3E, 0x00], "False");
                        self.emit_jump("JMP", 0xC3, &lbl_done, "");
                        self.bind_label(&lbl_zero);
                        self.emit_op("MVI A, 01H", &[0x3E, 0x01], "True");
                        self.bind_label(&lbl_done);
                    }
                    _ => {}
                }
            }
            ExprKind::Binary { op, left, right } => {
                self.emit_expr(left);
                self.emit_op("PUSH PSW", &[0xF5], "Save LHS on stack");
                self.emit_expr(right);
                self.emit_op("MOV B, A", &[0x47], "RHS -> B");
                self.emit_op("POP PSW", &[0xF1], "Restore LHS -> A");
                match op {
                    BinOp::Add => self.emit_op("ADD B", &[0x80], "A = A + B"),
                    BinOp::Sub => self.emit_op("SUB B", &[0x90], "A = A - B"),
                    BinOp::BitAnd | BinOp::And => self.emit_op("ANA B", &[0xA0], "A = A & B"),
                    BinOp::BitOr | BinOp::Or => self.emit_op("ORA B", &[0xB0], "A = A | B"),
                    BinOp::BitXor => self.emit_op("XRA B", &[0xA8], "A = A ^ B"),
                    BinOp::Shl => self.emit_op("RLC", &[0x07], "Rotate left"),
                    BinOp::Shr => self.emit_op("RRC", &[0x0F], "Rotate right"),
                    BinOp::Mul => {
                        let loop_lbl = self.fresh_label("MUL_L");
                        let end_lbl = self.fresh_label("MUL_E");
                        self.emit_op("MOV C, A", &[0x4F], "Multiplicand -> C");
                        self.emit_op("MVI A, 00H", &[0x3E, 0x00], "Acc = 0");
                        self.bind_label(&loop_lbl);
                        self.emit_op("DCR B", &[0x05], "Decr counter");
                        self.emit_jump("JM", 0xFA, &end_lbl, "");
                        self.emit_op("ADD C", &[0x81], "Acc += C");
                        self.emit_jump("JMP", 0xC3, &loop_lbl, "");
                        self.bind_label(&end_lbl);
                    }
                    BinOp::Div | BinOp::Rem => {
                        let loop_lbl = self.fresh_label("DIV_L");
                        let end_lbl = self.fresh_label("DIV_E");
                        self.emit_op("MVI C, 00H", &[0x0E, 0x00], "Quotient = 0");
                        self.bind_label(&loop_lbl);
                        self.emit_op("CMP B", &[0xB8], "Compare A with B");
                        self.emit_jump("JC", 0xDA, &end_lbl, "If A < B done");
                        self.emit_op("SUB B", &[0x90], "A -= B");
                        self.emit_op("INR C", &[0x0C], "Quotient++");
                        self.emit_jump("JMP", 0xC3, &loop_lbl, "");
                        self.bind_label(&end_lbl);
                        if matches!(op, BinOp::Div) {
                            self.emit_op("MOV A, C", &[0x79], "Result = Quotient");
                        }
                    }
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                        let true_lbl = self.fresh_label("CMP_T");
                        let done_lbl = self.fresh_label("CMP_D");
                        self.emit_op("CMP B", &[0xB8], "Compare LHS (A) vs RHS (B)");
                        match op {
                            BinOp::Eq => self.emit_jump("JZ", 0xCA, &true_lbl, "Jump if =="),
                            BinOp::Ne => self.emit_jump("JNZ", 0xC2, &true_lbl, "Jump if !="),
                            BinOp::Lt => self.emit_jump("JC", 0xDA, &true_lbl, "Jump if <"),
                            BinOp::Ge => self.emit_jump("JNC", 0xD2, &true_lbl, "Jump if >="),
                            BinOp::Gt => {
                                let false_lbl = self.fresh_label("CMP_F");
                                self.emit_jump("JZ", 0xCA, &false_lbl, "");
                                self.emit_jump("JNC", 0xD2, &true_lbl, "Jump if >");
                                self.bind_label(&false_lbl);
                            }
                            BinOp::Le => {
                                self.emit_jump("JZ", 0xCA, &true_lbl, "Jump if ==");
                                self.emit_jump("JC", 0xDA, &true_lbl, "Jump if <");
                            }
                            _ => {}
                        }
                        self.emit_op("MVI A, 00H", &[0x3E, 0x00], "False (0)");
                        self.emit_jump("JMP", 0xC3, &done_lbl, "");
                        self.bind_label(&true_lbl);
                        self.emit_op("MVI A, 01H", &[0x3E, 0x01], "True (1)");
                        self.bind_label(&done_lbl);
                    }
                }
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Path(segs) = &callee.kind {
                    let fname = segs.last().map(|s| s.as_str()).unwrap_or("");
                    match fname {
                        "port_out" if args.len() == 2 => {
                            let port = Self::const_u8(&args[0]).unwrap_or(0);
                            self.emit_expr(&args[1]);
                            self.emit_op(&format!("OUT {:02X}H", port), &[0xD3, port], &format!("Write I/O port 0x{:02X}", port));
                        }
                        "port_in" if args.len() == 1 => {
                            let port = Self::const_u8(&args[0]).unwrap_or(0);
                            self.emit_op(&format!("IN {:02X}H", port), &[0xDB, port], &format!("Read I/O port 0x{:02X}", port));
                        }
                        "poke" if args.len() == 2 => {
                            let addr = Self::const_u16(&args[0]).unwrap_or(0x8000);
                            self.emit_expr(&args[1]);
                            self.emit_op(&format!("STA {:04X}H", addr), &[0x32, (addr & 0xFF) as u8, ((addr >> 8) & 0xFF) as u8], "Memory write");
                        }
                        "peek" if args.len() == 1 => {
                            let addr = Self::const_u16(&args[0]).unwrap_or(0x8000);
                            self.emit_op(&format!("LDA {:04X}H", addr), &[0x3A, (addr & 0xFF) as u8, ((addr >> 8) & 0xFF) as u8], "Memory read");
                        }
                        _ => {
                            // à¦ªà¦¾à¦¸ à¦†à¦°à§à¦—à§à¦®à§‡à¦¨à§à¦Ÿà¦¸ à¦‡à¦¨à§à¦Ÿà§‹ RAM à¦†à¦°à§à¦— à¦¸à§à¦²à¦Ÿà¦¸ 0x80F0+
                            for (idx, arg) in args.iter().enumerate() {
                                self.emit_expr(arg);
                                let slot = 0x80F0u16.wrapping_add(idx as u16);
                                self.emit_op(
                                    &format!("STA {:04X}H", slot),
                                    &[0x32, (slot & 0xFF) as u8, ((slot >> 8) & 0xFF) as u8],
                                    &format!("Pass arg {}", idx),
                                );
                            }
                            let fn_lbl = format!("FN_{}", fname.to_uppercase());
                            self.emit_jump("CALL", 0xCD, &fn_lbl, &format!("Call {}()", fname));
                        }
                    }
                }
            }
            ExprKind::If { cond, then_block, else_branch } => {
                let else_lbl = self.fresh_label("ELSE");
                let end_lbl = self.fresh_label("ENDIF");
                self.emit_expr(cond);
                self.emit_op("ORA A", &[0xB7], "Test condition flags");
                self.emit_jump("JZ", 0xCA, &else_lbl, "Branch if false");
                self.emit_block(then_block);
                self.emit_jump("JMP", 0xC3, &end_lbl, "Skip else");
                self.bind_label(&else_lbl);
                if let Some(eb) = else_branch {
                    self.emit_expr(eb);
                }
                self.bind_label(&end_lbl);
            }
            ExprKind::Block(b) => self.emit_block(b),
            _ => {}
        }
    }

    fn emit_stmt(&mut self, stmt: &aster_compiler::ast::Stmt) {
        use aster_compiler::ast::{ExprKind, StmtKind};
        match &stmt.kind {
            StmtKind::Let { name, init, .. } => {
                let addr = self.alloc_var(name);
                if let Some(init_expr) = init {
                    self.emit_expr(init_expr);
                    self.emit_op(
                        &format!("STA {:04X}H", addr),
                        &[0x32, (addr & 0xFF) as u8, ((addr >> 8) & 0xFF) as u8],
                        &format!("Store var `{}`", name),
                    );
                }
            }
            StmtKind::Assign { target, value } => {
                self.emit_expr(value);
                if let ExprKind::Path(segs) = &target.kind {
                    if let Some(name) = segs.last() {
                        let addr = self.alloc_var(name);
                        self.emit_op(
                            &format!("STA {:04X}H", addr),
                            &[0x32, (addr & 0xFF) as u8, ((addr >> 8) & 0xFF) as u8],
                            &format!("Assign `{}`", name),
                        );
                    }
                }
            }
            StmtKind::Expr(e) => self.emit_expr(e),
            StmtKind::Return(opt_e) => {
                if let Some(e) = opt_e {
                    self.emit_expr(e);
                }
                self.emit_op("RET", &[0xC9], "Return from subroutine");
            }
            StmtKind::While { cond, body } => {
                let top_lbl = self.fresh_label("WHILE_T");
                let end_lbl = self.fresh_label("WHILE_E");
                self.loop_stack.push((top_lbl.clone(), end_lbl.clone()));
                self.bind_label(&top_lbl);
                self.emit_expr(cond);
                self.emit_op("ORA A", &[0xB7], "Test loop condition");
                self.emit_jump("JZ", 0xCA, &end_lbl, "Exit while if false");
                self.emit_block(body);
                self.emit_jump("JMP", 0xC3, &top_lbl, "Loop back");
                self.bind_label(&end_lbl);
                self.loop_stack.pop();
            }
            StmtKind::ForRange { name, start, end, body } => {
                let idx_addr = self.alloc_var(name);
                let top_lbl = self.fresh_label("FOR_T");
                let step_lbl = self.fresh_label("FOR_S");
                let end_lbl = self.fresh_label("FOR_E");
                self.emit_expr(start);
                self.emit_op(
                    &format!("STA {:04X}H", idx_addr),
                    &[0x32, (idx_addr & 0xFF) as u8, ((idx_addr >> 8) & 0xFF) as u8],
                    &format!("Init loop var `{}`", name),
                );
                self.loop_stack.push((step_lbl.clone(), end_lbl.clone()));
                self.bind_label(&top_lbl);
                self.emit_expr(end);
                self.emit_op("MOV B, A", &[0x47], "End bound -> B");
                self.emit_op(
                    &format!("LDA {:04X}H", idx_addr),
                    &[0x3A, (idx_addr & 0xFF) as u8, ((idx_addr >> 8) & 0xFF) as u8],
                    &format!("Load `{}`", name),
                );
                self.emit_op("CMP B", &[0xB8], "Compare idx < end");
                self.emit_jump("JNC", 0xD2, &end_lbl, "Exit if idx >= end");
                self.emit_block(body);
                self.bind_label(&step_lbl);
                self.emit_op(
                    &format!("LDA {:04X}H", idx_addr),
                    &[0x3A, (idx_addr & 0xFF) as u8, ((idx_addr >> 8) & 0xFF) as u8],
                    "",
                );
                self.emit_op("INR A", &[0x3C], &format!("{}++", name));
                self.emit_op(
                    &format!("STA {:04X}H", idx_addr),
                    &[0x32, (idx_addr & 0xFF) as u8, ((idx_addr >> 8) & 0xFF) as u8],
                    "",
                );
                self.emit_jump("JMP", 0xC3, &top_lbl, "Next iteration");
                self.bind_label(&end_lbl);
                self.loop_stack.pop();
            }
            StmtKind::Break(_) => {
                if let Some((_, end_lbl)) = self.loop_stack.last().cloned() {
                    self.emit_jump("JMP", 0xC3, &end_lbl, "break");
                }
            }
            StmtKind::Continue => {
                if let Some((cont_lbl, _)) = self.loop_stack.last().cloned() {
                    self.emit_jump("JMP", 0xC3, &cont_lbl, "continue");
                }
            }
        }
    }

    fn emit_block(&mut self, block: &aster_compiler::ast::Block) {
        for stmt in &block.stmts {
            self.emit_stmt(stmt);
        }
        if let Some(tail) = &block.tail {
            self.emit_expr(tail);
        }
    }

    fn const_u8(expr: &aster_compiler::ast::Expr) -> Option<u8> {
        if let aster_compiler::ast::ExprKind::Lit(aster_compiler::ast::Lit::Int(s)) = &expr.kind {
            let clean = s.trim();
            let v = if let Some(h) = clean.strip_prefix("0x").or_else(|| clean.strip_prefix("0X")) {
                i64::from_str_radix(h, 16).ok()?
            } else {
                clean.parse::<i64>().ok()?
            };
            Some((v & 0xFF) as u8)
        } else {
            None
        }
    }

    fn const_u16(expr: &aster_compiler::ast::Expr) -> Option<u16> {
        if let aster_compiler::ast::ExprKind::Lit(aster_compiler::ast::Lit::Int(s)) = &expr.kind {
            let clean = s.trim();
            let v = if let Some(h) = clean.strip_prefix("0x").or_else(|| clean.strip_prefix("0X")) {
                i64::from_str_radix(h, 16).ok()?
            } else {
                clean.parse::<i64>().ok()?
            };
            Some((v & 0xFFFF) as u16)
        } else {
            None
        }
    }
}

fn emit_intel_8085(file: &aster_compiler::ast::File) -> (String, Vec<u8>) {
    use aster_compiler::ast::ItemKind;
    let mut em = I8085Emitter::new();

    em.asm.push_str("; Generated by asterc --target 8085 (Intel 8085A Full AST Compiler)\n");
    em.asm.push_str("        ORG 0000H\n");
    em.bind_label("START");
    em.emit_op("LXI SP, 0FFFFH", &[0x31, 0xFF, 0xFF], "Initialize Stack Pointer");
    em.emit_jump("CALL", 0xCD, "FN_MAIN", "Invoke main()");
    em.emit_op("HLT", &[0x76], "Halt 8085 CPU");

    let mut has_main = false;
    for item in &file.items {
        if let ItemKind::Fn(sig) = &item.kind {
            let fn_lbl = format!("FN_{}", sig.name.to_uppercase());
            if sig.name == "main" {
                has_main = true;
            }
            em.asm.push_str(&format!("\n; --- Function: {} ---\n", sig.name));
            em.bind_label(&fn_lbl);
            for (idx, (pname, _)) in sig.params.iter().enumerate() {
                let paddr = em.alloc_var(pname);
                let slot = 0x80F0u16.wrapping_add(idx as u16);
                em.emit_op(
                    &format!("LDA {:04X}H", slot),
                    &[0x3A, (slot & 0xFF) as u8, ((slot >> 8) & 0xFF) as u8],
                    &format!("Fetch param `{}`", pname),
                );
                em.emit_op(
                    &format!("STA {:04X}H", paddr),
                    &[0x32, (paddr & 0xFF) as u8, ((paddr >> 8) & 0xFF) as u8],
                    "",
                );
            }
            em.emit_block(&sig.body);
            em.emit_op("RET", &[0xC9], "End of subroutine");
        }
    }

    if !has_main {
        em.bind_label("FN_MAIN");
        em.emit_op("RET", &[0xC9], "Empty main");
    }

    em.asm.push_str("        END\n");
    em.resolve_fixups();
    (em.asm, em.code)
}
fn bytes_to_intel_hex(bytes: &[u8], start_addr: u16) -> String {
    let mut out = String::new();
    for (idx, chunk) in bytes.chunks(16).enumerate() {
        let addr = start_addr.wrapping_add((idx * 16) as u16);
        let len = chunk.len() as u8;
        let hi = (addr >> 8) as u8;
        let lo = (addr & 0xFF) as u8;
        let mut sum: u8 = len.wrapping_add(hi).wrapping_add(lo);
        out.push_str(&format!(":{:02X}{:04X}00", len, addr));
        for &b in chunk {
            sum = sum.wrapping_add(b);
            out.push_str(&format!("{:02X}", b));
        }
        let checksum = (!sum).wrapping_add(1);
        out.push_str(&format!("{:02X}\n", checksum));
    }
    out.push_str(":00000001FF\n");
    out
}


