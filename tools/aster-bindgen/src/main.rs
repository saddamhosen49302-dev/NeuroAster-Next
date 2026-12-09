use std::env;
use std::fs;
use std::path::Path;
use std::process;

#[derive(Debug, Clone)]
struct CField {
    name: String,
    aster_ty: String,
}

#[derive(Debug, Clone)]
struct CStruct {
    name: String,
    fields: Vec<CField>,
}

#[derive(Debug, Clone)]
struct CFunc {
    name: String,
    params: Vec<(String, String)>,
    ret_ty: Option<String>,
}

#[derive(Debug, Clone)]
struct CConst {
    name: String,
    value: String,
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: aster-bindgen <header.h> [-o <output.ast>] [--lib <libname>]");
        process::exit(1);
    }

    let header_path = &args[1];
    let mut out_path: Option<String> = None;
    let mut lib_name: Option<String> = None;

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "-o" if i + 1 < args.len() => {
                out_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--lib" if i + 1 < args.len() => {
                lib_name = Some(args[i + 1].clone());
                i += 2;
            }
            _ => i += 1,
        }
    }

    let raw = fs::read_to_string(header_path).unwrap_or_else(|e| {
        eprintln!("Error reading {}: {}", header_path, e);
        process::exit(1);
    });

    let (consts, clean_code) = preprocess(&raw);
    let structs = parse_structs(&clean_code);
    let funcs = parse_functions(&clean_code);

    let generated = emit_aster(header_path, lib_name.as_deref(), &consts, &structs, &funcs);

    match out_path {
        Some(path) => {
            fs::write(&path, generated).expect("Failed to write output .ast file");
            println!("Generated Aster bindings -> {}", path);
        }
        None => print!("{}", generated),
    }
}

fn preprocess(src: &str) -> (Vec<CConst>, String) {
    let mut consts = Vec::new();
    let mut no_block_comments = String::new();
    let chars: Vec<char> = src.chars().collect();
    let mut idx = 0;

    while idx < chars.len() {
        if idx + 1 < chars.len() && chars[idx] == '/' && chars[idx + 1] == '*' {
            idx += 2;
            while idx + 1 < chars.len() && !(chars[idx] == '*' && chars[idx + 1] == '/') {
                idx += 1;
            }
            idx += 2;
        } else if idx + 1 < chars.len() && chars[idx] == '/' && chars[idx + 1] == '/' {
            while idx < chars.len() && chars[idx] != '\n' {
                idx += 1;
            }
        } else {
            no_block_comments.push(chars[idx]);
            idx += 1;
        }
    }

    let mut clean = String::new();
    for line in no_block_comments.trim_start_matches('\u{FEFF}').lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("#define ") {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() == 2 && !parts[0].contains('(') {
                let val = parts[1].trim_end_matches(&['u', 'U', 'l', 'L'][..]);
                if val.parse::<i64>().is_ok() || val.starts_with("0x") {
                    consts.push(CConst {
                        name: parts[0].to_string(),
                        value: val.to_string(),
                    });
                }
            }
            continue;
        }
        if trimmed.starts_with('#')
            || trimmed.starts_with("extern \"C\"")
            || trimmed == "}"
            || trimmed.is_empty()
        {
            continue;
        }
        clean.push_str(trimmed);
        clean.push(' ');
    }

    (consts, clean)
}

fn map_c_type(raw_ty: &str) -> String {
    let t = raw_ty
        .replace("const ", "")
        .replace("volatile ", "")
        .replace("struct ", "")
        .replace("unsigned ", "u_")
        .trim()
        .to_string();

    if t == "char*" || t == "char *" {
        return "str".to_string();
    }
    if t.ends_with('*') {
        let inner = t.trim_end_matches('*').trim();
        if inner == "void" {
            return "int".to_string();
        }
        return format!("*{}", map_c_type(inner));
    }

    match t.as_str() {
        "void" => "()".to_string(),
        "bool" | "_Bool" => "bool".to_string(),
        "char" | "int8_t" | "u_char" | "uint8_t" => "char".to_string(),
        "float" | "double" | "long double" => "float".to_string(),
        "int" | "short" | "long" | "long long" | "int16_t" | "int32_t" | "int64_t"
        | "u_int" | "u_short" | "u_long" | "u_long long" | "uint16_t" | "uint32_t"
        | "uint64_t" | "size_t" | "ssize_t" | "intptr_t" | "uintptr_t" => "int".to_string(),
        custom => custom.to_string(),
    }
}

fn parse_structs(code: &str) -> Vec<CStruct> {
    let mut structs = Vec::new();
    let mut rest = code;

    while let Some(start) = rest.find("typedef struct") {
        let after = &rest[start + "typedef struct".len()..];
        let Some(open_brace) = after.find('{') else { break };
        let Some(close_brace) = after[open_brace..].find('}') else { break };
        let body = &after[open_brace + 1..open_brace + close_brace];
        let tail = &after[open_brace + close_brace + 1..];
        let Some(semi) = tail.find(';') else { break };

        let struct_name = tail[..semi].trim().to_string();
        let mut fields = Vec::new();

        for stmt in body.split(';') {
            let s = stmt.trim();
            if s.is_empty() {
                continue;
            }
            if let Some((ty_part, name_part)) = split_type_and_name(s) {
                fields.push(CField {
                    name: name_part,
                    aster_ty: map_c_type(&ty_part),
                });
            }
        }

        if !struct_name.is_empty() {
            structs.push(CStruct {
                name: struct_name,
                fields,
            });
        }
        rest = &tail[semi + 1..];
    }

    structs
}

fn parse_functions(code: &str) -> Vec<CFunc> {
    let mut funcs = Vec::new();
    let mut depth = 0usize;
    let mut current = String::new();

    for ch in code.chars() {
        match ch {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ';' if depth == 0 => {
                let stmt = current.trim().to_string();
                current.clear();
                if stmt.starts_with("typedef ") || !stmt.contains('(') || !stmt.ends_with(')') {
                    continue;
                }
                if let Some(fn_item) = parse_single_fn(&stmt) {
                    funcs.push(fn_item);
                }
            }
            _ if depth == 0 => current.push(ch),
            _ => {}
        }
    }

    funcs
}

fn parse_single_fn(stmt: &str) -> Option<CFunc> {
    let open = stmt.find('(')?;
    let close = stmt.rfind(')')?;
    let head = stmt[..open].trim();
    let args_str = stmt[open + 1..close].trim();

    let (ret_raw, fn_name) = split_type_and_name(head)?;
    let mapped_ret = map_c_type(&ret_raw);
    let ret_ty = if mapped_ret == "()" { None } else { Some(mapped_ret) };

    let mut params = Vec::new();
    if !args_str.is_empty() && args_str != "void" {
        for (idx, param) in args_str.split(',').enumerate() {
            let p = param.trim();
            if p == "..." {
                continue;
            }
            if let Some((ty_part, name_part)) = split_type_and_name(p) {
                params.push((name_part, map_c_type(&ty_part)));
            } else {
                params.push((format!("arg{}", idx), map_c_type(p)));
            }
        }
    }

    Some(CFunc {
        name: fn_name,
        params,
        ret_ty,
    })
}

fn split_type_and_name(decl: &str) -> Option<(String, String)> {
    let normalized = decl.replace('*', "* ");
    let tokens: Vec<&str> = normalized.split_whitespace().collect();
    if tokens.len() < 2 {
        return None;
    }
    let name = tokens.last()?.trim_matches('*').to_string();
    let ty = tokens[..tokens.len() - 1].join(" ").replace(" *", "*");
    Some((ty, name))
}

fn emit_aster(
    header: &str,
    lib: Option<&str>,
    consts: &[CConst],
    structs: &[CStruct],
    funcs: &[CFunc],
) -> String {
    let mut out = String::new();
    let file_label = Path::new(header)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(header);

    out.push_str(&format!("// Auto-generated by aster-bindgen from `{}`\n", file_label));
    if let Some(l) = lib {
        out.push_str(&format!("// Link with: aster.toml -> [ffi] libs = [\"{}\"]\n", l));
    }
    out.push('\n');

    for c in consts {
        out.push_str(&format!("const {}: int = {};\n", c.name, c.value));
    }
    if !consts.is_empty() {
        out.push('\n');
    }

    for s in structs {
        out.push_str(&format!("pub struct {} {{\n", s.name));
        for f in &s.fields {
            out.push_str(&format!("    {}: {},\n", f.name, f.aster_ty));
        }
        out.push_str("}\n\n");
    }

    if !funcs.is_empty() {
        out.push_str("extern \"C\" {\n");
        for f in funcs {
            let params_str: Vec<String> = f
                .params
                .iter()
                .map(|(n, t)| format!("{}: {}", n, t))
                .collect();
            match &f.ret_ty {
                Some(r) => out.push_str(&format!(
                    "    pub fn {}({}) -> {};\n",
                    f.name,
                    params_str.join(", "),
                    r
                )),
                None => out.push_str(&format!("    pub fn {}({});\n", f.name, params_str.join(", "))),
            }
        }
        out.push_str("}\n");
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_bindings_from_c_header() {
        let h = r#"
            #define SENSOR_OK 0
            typedef struct {
                int channel;
                double temp;
            } Reading;
            int sensor_init(const char* port, int baud);
            Reading sensor_read(int ch);
        "#;
        let (consts, clean) = preprocess(h);
        let structs = parse_structs(&clean);
        let funcs = parse_functions(&clean);
        let ast = emit_aster("sensor.h", Some("sensor"), &consts, &structs, &funcs);

        assert!(ast.contains("const SENSOR_OK: int = 0;"));
        assert!(ast.contains("pub struct Reading {"));
        assert!(ast.contains("temp: float,"));
        assert!(ast.contains("pub fn sensor_init(port: str, baud: int) -> int;"));
        assert!(ast.contains("pub fn sensor_read(ch: int) -> Reading;"));
    }
}
