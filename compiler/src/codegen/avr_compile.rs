//! Arduino/AVR compilation: `.ino` -> `.hex` via `arduino-cli`.
#![allow(missing_docs)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Map an MCU shortname to an Arduino FQBN.
pub fn mcu_to_fqbn(mcu: &str) -> Result<&'static str, String> {
    match mcu {
        "uno" | "atmega328p" | "atmega328" => Ok("arduino:avr:uno"),
        "nano" => Ok("arduino:avr:nano"),
        "mega" | "atmega2560" => Ok("arduino:avr:mega"),
        "leonardo" | "atmega32u4" => Ok("arduino:avr:leonardo"),
        "micro" => Ok("arduino:avr:micro"),
        other => Err(format!(
            "unknown MCU: `{}` (use uno/nano/mega/leonardo/micro)",
            other
        )),
    }
}

/// Compile Aster-generated Arduino C source into an Intel HEX file.
pub fn compile_ino_to_hex(
    ino_source: &str,
    mcu: &str,
    hex_out: &Path,
    upload_port: Option<&str>,
) -> Result<(), String> {
    let fqbn = mcu_to_fqbn(mcu)?;

    if which("arduino-cli").is_none() {
        return Err(
            "arduino-cli not found in PATH (install: winget install ArduinoSA.CLI)".into(),
        );
    }

    let tmp_root = std::env::temp_dir().join(format!("aster_avr_{}", std::process::id()));
    if tmp_root.exists() {
        fs::remove_dir_all(&tmp_root).ok();
    }
    let sketch_dir = tmp_root.join("aster_sketch");
    fs::create_dir_all(&sketch_dir).map_err(|e| format!("cannot create temp sketch dir: {}", e))?;
    let ino_path = sketch_dir.join("aster_sketch.ino");
    fs::write(&ino_path, ino_source).map_err(|e| format!("cannot write .ino: {}", e))?;

    let build_dir = tmp_root.join("build");
    fs::create_dir_all(&build_dir).map_err(|e| format!("cannot create build dir: {}", e))?;

    let mut cmd = Command::new("arduino-cli");
    cmd.arg("compile")
        .arg("--fqbn")
        .arg(fqbn)
        .arg("--output-dir")
        .arg(&build_dir);
    if let Some(port) = upload_port {
        cmd.arg("--upload");
        if !port.is_empty() {
            cmd.arg("--port").arg(port);
        }
    }
    cmd.arg(&sketch_dir);
    let output = cmd.output()
        .map_err(|e| format!("failed to spawn arduino-cli: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        fs::remove_dir_all(&tmp_root).ok();
        return Err(format!("arduino-cli failed:\n{}\n{}", stderr, stdout));
    }

    let hex_file = build_dir.join("aster_sketch.ino.hex");
    if !hex_file.exists() {
        fs::remove_dir_all(&tmp_root).ok();
        return Err("arduino-cli produced no .hex file".into());
    }

    fs::copy(&hex_file, hex_out)
        .map_err(|e| format!("cannot write hex to {}: {}", hex_out.display(), e))?;

    fs::remove_dir_all(&tmp_root).ok();
    Ok(())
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
#[cfg(test)]
mod real_verify_avr_compile {
    use super::*;
    #[test]
    fn mcu_to_fqbn_maps_known_boards_and_rejects_unknown() {
        assert_eq!(mcu_to_fqbn("uno").unwrap(), "arduino:avr:uno");
        assert_eq!(mcu_to_fqbn("nano").unwrap(), "arduino:avr:nano");
        assert!(mcu_to_fqbn("unknown_mcu_xyz").is_err());
    }
}
