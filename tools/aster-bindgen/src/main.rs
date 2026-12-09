use std::env;
use std::fs;
use std::process;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: aster-bindgen <header.h> [-o <output.ast>] [--lib <libname>] [--clang]");
        process::exit(1);
    }

    let use_clang = args.iter().any(|a| a == "--clang");
    let mut header_path: Option<String> = None;
    let mut out_path: Option<String> = None;
    let mut lib_name: Option<String> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--clang" => i += 1,
            "-o" if i + 1 < args.len() => {
                out_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--lib" if i + 1 < args.len() => {
                lib_name = Some(args[i + 1].clone());
                i += 2;
            }
            arg if !arg.starts_with('-') && header_path.is_none() => {
                header_path = Some(arg.to_string());
                i += 1;
            }
            _ => i += 1,
        }
    }

    let Some(header_path) = header_path else {
        eprintln!("Usage: aster-bindgen <header.h> [-o <output.ast>] [--lib <libname>] [--clang]");
        process::exit(1);
    };

    let generated = if use_clang {
        match aster_bindgen::clang_ast::parse_header_with_clang(&header_path) {
            Ok(model) => aster_bindgen::clang_ast::emit_aster_bindings_from_clang_ast(&model),
            Err(err) => {
                eprintln!("{err}");
                process::exit(1);
            }
        }
    } else {
        let raw = fs::read_to_string(&header_path).unwrap_or_else(|e| {
            eprintln!("Error reading {}: {}", header_path, e);
            process::exit(1);
        });
        aster_bindgen::generate_bindings(&header_path, &raw, lib_name.as_deref())
    };

    match out_path {
        Some(path) => {
            fs::write(&path, generated).expect("Failed to write output .ast file");
            println!("Generated Aster bindings -> {}", path);
        }
        None => println!("{}", generated),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn generates_bindings_from_c_header() {
        let h = "\u{FEFF}#define SENSOR_OK 0\ntypedef struct { int channel; double temp; } Reading;\nint sensor_init(const char* port, int baud);\nReading sensor_read(int ch);\n";
        let ast = aster_bindgen::generate_bindings("sensor.h", h, Some("sensor"));
        assert!(ast.contains("pub fn SENSOR_OK() -> int { return 0; }"));
        assert!(ast.contains("pub struct Reading {"));
        assert!(ast.contains("temp: float,"));
        assert!(ast.contains("fn sensor_init(port: str, baud: int) -> int;"));
        assert!(ast.contains("fn sensor_read(ch: int) -> Reading;"));
    }
}