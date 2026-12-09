use serde_json::Value;
use std::collections::BTreeMap;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedEnumVariant {
    pub name: String,
    pub value: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedEnum {
    pub name: String,
    pub variants: Vec<ParsedEnumVariant>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedField {
    pub name: String,
    pub aster_type: String,
    pub is_fn_ptr: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedStruct {
    pub name: String,
    pub fields: Vec<ParsedField>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedFnParam {
    pub name: String,
    pub aster_type: String,
    pub is_fn_ptr: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedFunction {
    pub name: String,
    pub params: Vec<ParsedFnParam>,
    pub return_type: String,
    pub returns_fn_ptr: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClangAstModel {
    pub enums: Vec<ParsedEnum>,
    pub structs: Vec<ParsedStruct>,
    pub functions: Vec<ParsedFunction>,
}

/// Runs `clang -Xclang -ast-dump=json -fsyntax-only <header>` (with `zig cc` fallback)
/// and extracts enums, nested structs, and function pointers.
pub fn parse_header_with_clang(header_path: &str) -> Result<ClangAstModel, String> {
    let json_text = dump_clang_ast_json(header_path)?;
    parse_clang_ast_json_str(&json_text)
}

fn dump_clang_ast_json(header_path: &str) -> Result<String, String> {
    let candidates: &[(&str, &[&str])] = &[
        ("clang", &["-Xclang", "-ast-dump=json", "-fsyntax-only"]),
        ("zig", &["clang", "-Xclang", "-ast-dump=json", "-fsyntax-only"]),
    ];

    let mut errors = Vec::new();
    for (bin, args) in candidates {
        match Command::new(bin).args(*args).arg(header_path).output() {
            Ok(out) if out.status.success() => {
                return String::from_utf8(out.stdout)
                    .map_err(|e| format!("Invalid UTF-8 in Clang AST dump: {e}"));
            }
            Ok(out) => {
                let stderr = String::from_utf8_lossy(&out.stderr);
                errors.push(format!("{bin} exited with {}: {}", out.status, stderr.trim()));
            }
            Err(err) => {
                errors.push(format!("{bin} failed to launch: {err}"));
            }
        }
    }

    Err(format!(
        "Failed to dump Clang JSON AST for `{header_path}`: {}",
        errors.join(" | ")
    ))
}
pub fn parse_clang_ast_json_str(json_text: &str) -> Result<ClangAstModel, String> {
    let root: Value = serde_json::from_str(json_text)
        .map_err(|e| format!("Invalid Clang JSON AST: {e}"))?;

    let mut model = ClangAstModel::default();
    let Some(top_decls) = root.get("inner").and_then(|v| v.as_array()) else {
        return Ok(model);
    };

    for decl in top_decls {
        if !is_primary_file_decl(decl) {
            continue;
        }
        visit_decl(decl, None, &mut model);
    }

    Ok(model)
}

fn is_primary_file_decl(decl: &Value) -> bool {
    let is_implicit = decl.get("isImplicit").and_then(|b| b.as_bool()).unwrap_or(false);
    if is_implicit {
        return false;
    }
    if let Some(loc) = decl.get("loc") {
        if loc.get("includedFrom").is_some() {
            return false;
        }
        if let Some(exp_loc) = loc.get("expansionLoc") {
            if exp_loc.get("includedFrom").is_some() {
                return false;
            }
        }
    }
    true
}

fn visit_decl(decl: &Value, parent_struct: Option<&str>, model: &mut ClangAstModel) {
    let kind = decl.get("kind").and_then(|k| k.as_str()).unwrap_or("");
    match kind {
        "EnumDecl" => {
            if let Some(enum_item) = parse_enum_decl(decl, parent_struct) {
                model.enums.push(enum_item);
            }
        }
        "RecordDecl" => {
            let tag = decl.get("tagUsed").and_then(|t| t.as_str()).unwrap_or("struct");
            if tag != "struct" && tag != "union" {
                return;
            }
            let raw_name = decl
                .get("name")
                .and_then(|n| n.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());

            let struct_name = match (parent_struct, raw_name) {
                (Some(p), Some(n)) => format!("{p}_{n}"),
                (Some(p), None) => format!("{p}_Nested"),
                (None, Some(n)) => n,
                (None, None) => return,
            };

            let mut fields = Vec::new();
            if let Some(children) = decl.get("inner").and_then(|v| v.as_array()) {
                for child in children {
                    let ckind = child.get("kind").and_then(|k| k.as_str()).unwrap_or("");
                    match ckind {
                        "FieldDecl" => {
                            if let Some(f) = parse_field_decl(child, &struct_name) {
                                fields.push(f);
                            }
                        }
                        "RecordDecl" | "EnumDecl" => {
                            visit_decl(child, Some(&struct_name), model);
                        }
                        _ => {}
                    }
                }
            }

            let is_complete = decl
                .get("completeDefinition")
                .and_then(|b| b.as_bool())
                .unwrap_or(!fields.is_empty());
            if is_complete || !fields.is_empty() {
                model.structs.push(ParsedStruct {
                    name: struct_name,
                    fields,
                });
            }
        }
        "FunctionDecl" => {
            if let Some(fn_item) = parse_function_decl(decl) {
                model.functions.push(fn_item);
            }
        }
        _ => {}
    }
}

fn parse_enum_decl(decl: &Value, parent_struct: Option<&str>) -> Option<ParsedEnum> {
    let base_name = decl
        .get("name")
        .and_then(|n| n.as_str())
        .filter(|s| !s.is_empty())?;
    let name = match parent_struct {
        Some(p) => format!("{p}_{base_name}"),
        None => base_name.to_string(),
    };

    let mut variants = Vec::new();
    let mut next_val: i64 = 0;

    if let Some(children) = decl.get("inner").and_then(|v| v.as_array()) {
        for child in children {
            if child.get("kind").and_then(|k| k.as_str()) != Some("EnumConstantDecl") {
                continue;
            }
            let Some(vname) = child.get("name").and_then(|n| n.as_str()) else {
                continue;
            };
            let val = extract_enum_constant_value(child).unwrap_or(next_val);
            variants.push(ParsedEnumVariant {
                name: vname.to_string(),
                value: val,
            });
            next_val = val.saturating_add(1);
        }
    }

    Some(ParsedEnum { name, variants })
}

fn extract_enum_constant_value(node: &Value) -> Option<i64> {
    if let Some(v) = node.get("value").and_then(|v| v.as_i64()) {
        return Some(v);
    }
    if let Some(s) = node.get("value").and_then(|v| v.as_str()) {
        if let Ok(n) = s.trim().parse::<i64>() {
            return Some(n);
        }
    }
    if let Some(children) = node.get("inner").and_then(|v| v.as_array()) {
        for c in children {
            if let Some(v) = extract_enum_constant_value(c) {
                return Some(v);
            }
        }
    }
    None
}

fn parse_field_decl(decl: &Value, parent_struct: &str) -> Option<ParsedField> {
    let name = decl
        .get("name")
        .and_then(|n| n.as_str())
        .filter(|s| !s.is_empty())?
        .to_string();

    let type_obj = decl.get("type");
    let (aster_type, is_fn_ptr) = map_clang_type(type_obj, Some(parent_struct));

    Some(ParsedField {
        name,
        aster_type,
        is_fn_ptr,
    })
}

fn parse_function_decl(decl: &Value) -> Option<ParsedFunction> {
    let name = decl
        .get("name")
        .and_then(|n| n.as_str())
        .filter(|s| !s.is_empty())?
        .to_string();

    let mut params = Vec::new();
    let mut param_idx: usize = 0;

    if let Some(children) = decl.get("inner").and_then(|v| v.as_array()) {
        for child in children {
            if child.get("kind").and_then(|k| k.as_str()) == Some("ParmVarDecl") {
                let pname = child
                    .get("name")
                    .and_then(|n| n.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| {
                        let n = format!("arg{param_idx}");
                        param_idx += 1;
                        n
                    });
                let (aster_type, is_fn_ptr) = map_clang_type(child.get("type"), None);
                params.push(ParsedFnParam {
                    name: pname,
                    aster_type,
                    is_fn_ptr,
                });
            }
        }
    }

    let full_qual = decl
        .get("type")
        .and_then(|t| t.get("qualType"))
        .and_then(|q| q.as_str())
        .unwrap_or("");
    let ret_qual = if let Some(idx) = full_qual.find('(') {
        full_qual[..idx].trim()
    } else {
        full_qual.trim()
    };
    let ret_qual_clean = if ret_qual.is_empty() { "void" } else { ret_qual };
    let returns_fn_ptr = ret_qual_clean.contains("(*");
    let return_type = map_c_type_str(ret_qual_clean, None);

    Some(ParsedFunction {
        name,
        params,
        return_type,
        returns_fn_ptr,
    })
}

fn map_clang_type(type_node: Option<&Value>, parent_struct: Option<&str>) -> (String, bool) {
    let Some(tnode) = type_node else {
        return ("int".to_string(), false);
    };

    let qual = tnode
        .get("qualType")
        .and_then(|q| q.as_str())
        .unwrap_or("");

    if is_function_pointer_qual(qual) {
        let sig = format_fn_ptr_signature(qual, parent_struct);
        return (sig, true);
    }

    if let Some(stripped) = qual.strip_prefix("struct ") {
        let clean = stripped
            .split_whitespace()
            .next()
            .unwrap_or(stripped)
            .replace("::", "_");
        if let Some(p) = parent_struct {
            if clean != p && !clean.starts_with(&format!("{p}_")) {
                return (format!("{p}_{clean}"), false);
            }
        }
        return (clean, false);
    }

    (map_c_type_str(qual, parent_struct), false)
}

fn is_function_pointer_qual(qual: &str) -> bool {
    qual.contains("(*")
}

fn format_fn_ptr_signature(qual: &str, parent_struct: Option<&str>) -> String {
    let ret_part = qual.split("(*").next().unwrap_or("void").trim();
    let aster_ret = map_c_type_str(ret_part, parent_struct);

    // For `void (*)(int)` or `void (*cb)(int)`, find the `)` closing `(*...)` and then the `(...)` parameter list
    let after_star = qual.split("(*").nth(1).unwrap_or("");
    let params_part = if let Some(close_name_idx) = after_star.find(')') {
        let rest = after_star[close_name_idx + 1..].trim();
        if let Some(open_p) = rest.find('(') {
            if let Some(close_p) = rest.rfind(')') {
                if close_p > open_p {
                    &rest[open_p + 1..close_p]
                } else {
                    ""
                }
            } else {
                ""
            }
        } else {
            ""
        }
    } else {
        ""
    };

    let params_clean = params_part.trim();
    if params_clean.is_empty() || params_clean == "void" {
        if aster_ret == "()" {
            "fn()".to_string()
        } else {
            format!("fn() -> {aster_ret}")
        }
    } else {
        let mapped_params: Vec<String> = params_clean
            .split(',')
            .map(|p| map_c_type_str(p.trim(), parent_struct))
            .collect();
        if aster_ret == "()" {
            format!("fn({})", mapped_params.join(", "))
        } else {
            format!("fn({}) -> {aster_ret}", mapped_params.join(", "))
        }
    }
}

fn map_c_type_str(raw: &str, _parent_struct: Option<&str>) -> String {
    let mut s = raw.trim().to_string();
    for kw in ["const ", "volatile ", "restrict ", "struct ", "enum ", "union "] {
        s = s.replace(kw, "");
    }
    s = s.trim().to_string();

    if s.contains("(*") {
        return format_fn_ptr_signature(&s, _parent_struct);
    }
    if s.contains('*') {
        let inner = s.replace('*', "").trim().to_string();
        if inner.contains("char") {
            return "str".to_string();
        }
        return "int".to_string();
    }

    match s.as_str() {
        "void" => "()".to_string(),
        "bool" | "_Bool" => "bool".to_string(),
        "char" | "signed char" | "int8_t" => "char".to_string(),
        "unsigned char" | "uint8_t" => "char".to_string(),
        "short" | "short int" | "signed short" | "int16_t" => "int".to_string(),
        "unsigned short" | "uint16_t" => "int".to_string(),
        "int" | "signed" | "signed int" | "int32_t" => "int".to_string(),
        "unsigned" | "unsigned int" | "uint32_t" => "int".to_string(),
        "long" | "long int" | "signed long" | "long long" | "long long int" | "int64_t" => {
            "int".to_string()
        }
        "unsigned long" | "unsigned long int" | "unsigned long long" | "uint64_t" | "size_t" => {
            "int".to_string()
        }
        "float" => "float".to_string(),
        "double" | "long double" => "float".to_string(),
        other if !other.is_empty() => other.replace("::", "_"),
        _ => "int".to_string(),
    }
}

/// Emits Aster FFI bindings (.ast) from a parsed `ClangAstModel`.
pub fn emit_aster_bindings_from_clang_ast(model: &ClangAstModel) -> String {
    let mut out = String::new();
    out.push_str("// Generated by aster-bindgen (--clang AST JSON parser)\n\n");

    for e in &model.enums {
        out.push_str(&format!("// enum {}\n", e.name));
        for v in &e.variants {
            out.push_str(&format!("pub fn {}_{}() -> int {{ return {}; }}\n", e.name, v.name, v.value));
        }
        out.push('\n');
    }

    for st in &model.structs {
        out.push_str(&format!("pub struct {} {{\n", st.name));
        for f in &st.fields {
            if f.is_fn_ptr {
                out.push_str(&format!("    {}: {}, // fn ptr\n", f.name, f.aster_type));
            } else {
                out.push_str(&format!("    {}: {},\n", f.name, f.aster_type));
            }
        }
        out.push_str("}\n\n");
    }

    if !model.functions.is_empty() {
        out.push_str("extern \"C\" {\n");
        for func in &model.functions {
            let params_str: Vec<String> = func
                .params
                .iter()
                .map(|p| {
                    if p.is_fn_ptr {
                        format!("{}: {} /* fn ptr */", p.name, p.aster_type)
                    } else {
                        format!("{}: {}", p.name, p.aster_type)
                    }
                })
                .collect();
            if func.return_type == "()" {
                out.push_str(&format!("    fn {}({});\n", func.name, params_str.join(", ")));
            } else {
                out.push_str(&format!(
                    "    fn {}({}) -> {};\n",
                    func.name,
                    params_str.join(", "),
                    func.return_type
                ));
            }
        }
        out.push_str("}\n");
    }

    let _summary: BTreeMap<&str, usize> = BTreeMap::from([
        ("enums", model.enums.len()),
        ("structs", model.structs.len()),
        ("functions", model.functions.len()),
    ]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_enum_nested_struct_and_fn_pointers_from_clang_json() {
        let sample_json = r#"{
          "kind": "TranslationUnitDecl",
          "inner": [
            {
              "kind": "EnumDecl",
              "name": "LedMode",
              "inner": [
                { "kind": "EnumConstantDecl", "name": "LED_OFF", "value": 0 },
                { "kind": "EnumConstantDecl", "name": "LED_ON", "value": 1 },
                { "kind": "EnumConstantDecl", "name": "LED_BLINK" }
              ]
            },
            {
              "kind": "RecordDecl",
              "tagUsed": "struct",
              "name": "OuterDevice",
              "completeDefinition": true,
              "inner": [
                {
                  "kind": "RecordDecl",
                  "tagUsed": "struct",
                  "name": "InnerConfig",
                  "completeDefinition": true,
                  "inner": [
                    {
                      "kind": "FieldDecl",
                      "name": "pin",
                      "type": { "qualType": "uint8_t" }
                    }
                  ]
                },
                {
                  "kind": "FieldDecl",
                  "name": "cfg",
                  "type": { "qualType": "struct InnerConfig" }
                },
                {
                  "kind": "FieldDecl",
                  "name": "on_tick",
                  "type": { "qualType": "void (*)(int)" }
                }
              ]
            },
            {
              "kind": "FunctionDecl",
              "name": "register_handler",
              "type": { "qualType": "int (void (*)(int), const char *)" },
              "inner": [
                {
                  "kind": "ParmVarDecl",
                  "name": "cb",
                  "type": { "qualType": "void (*)(int)" }
                },
                {
                  "kind": "ParmVarDecl",
                  "name": "tag",
                  "type": { "qualType": "const char *" }
                }
              ]
            }
          ]
        }"#;

        let model = parse_clang_ast_json_str(sample_json).expect("valid JSON AST");
        assert_eq!(model.enums.len(), 1);
        assert_eq!(model.enums[0].name, "LedMode");
        assert_eq!(model.enums[0].variants[2].value, 2);

        assert!(model.structs.iter().any(|s| s.name == "OuterDevice_InnerConfig"));
        let outer = model
            .structs
            .iter()
            .find(|s| s.name == "OuterDevice")
            .expect("OuterDevice");
        assert!(outer.fields.iter().any(|f| f.name == "on_tick" && f.is_fn_ptr));

        assert_eq!(model.functions.len(), 1);
        assert!(model.functions[0].params[0].is_fn_ptr);
        assert!(model.functions[0].params[0].aster_type.starts_with("fn("));

        let ast_out = emit_aster_bindings_from_clang_ast(&model);
        assert!(ast_out.contains("const LedMode_LED_BLINK: i64 = 2;"));
        assert!(ast_out.contains("pub struct OuterDevice_InnerConfig"));
        assert!(ast_out.contains("fn register_handler(cb: fn(i32) /* fn ptr */, tag: str) -> i32;"));
    }
}
/// Renders a parsed ClangAstModel into Aster FFI bindings.
pub fn render_clang_model(model: &ClangAstModel) -> String {
    let mut out = String::new();
    out.push_str("// Generated by aster-bindgen (--clang AST JSON parser)\n\n");

    for e in &model.enums {
        out.push_str(&format!("// enum {}\n", e.name));
        for v in &e.variants {
            out.push_str(&format!("pub fn {}_{}() -> int {{ return {}; }}\n", e.name, v.name, v.value));
        }
        out.push('\n');
    }

    for s in &model.structs {
        out.push_str(&format!("pub struct {} {{\n", s.name));
        for f in &s.fields {
            if f.is_fn_ptr {
                out.push_str(&format!("    {}: {}, // fn ptr\n", f.name, f.aster_type));
            } else {
                out.push_str(&format!("    {}: {},\n", f.name, f.aster_type));
            }
        }
        out.push_str("}\n\n");
    }

    if !model.functions.is_empty() {
        out.push_str("extern \"C\" {\n");
        for func in &model.functions {
            let params_str = func
                .params
                .iter()
                .map(|p| {
                    if p.is_fn_ptr {
                        format!("{}: {} /* fn ptr */", p.name, p.aster_type)
                    } else {
                        format!("{}: {}", p.name, p.aster_type)
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            if func.return_type == "()" || func.return_type == "void" {
                out.push_str(&format!("    fn {}({});\n", func.name, params_str));
            } else if func.returns_fn_ptr {
                out.push_str(&format!(
                    "    fn {}({}) -> {} /* fn ptr */;\n",
                    func.name, params_str, func.return_type
                ));
            } else {
                out.push_str(&format!(
                    "    fn {}({}) -> {};\n",
                    func.name, params_str, func.return_type
                ));
            }
        }
        out.push_str("}\n");
    }

    out
}