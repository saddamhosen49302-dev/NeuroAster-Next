//! Diagnostics pipeline for LSP: content -> LSP diagnostics.
//!
//! Combines parser + generic bounds + semantic analysis with
//! target static safety checks (`E0901`–`E0904`).

use aster_compiler::codegen::{specialize_generic_fns, validate_generic_bounds};
use aster_compiler::diagnostics::{Diagnostic as AstDiag, Severity as AstSev};
use aster_compiler::parser;
use aster_compiler::sema;
use tower_lsp::lsp_types::{Diagnostic, DiagnosticSeverity, NumberOrString, Position, Range};

use crate::position::byte_to_position;
use crate::safety_and_stdlib::analyze_document_safety;

pub fn check_content(content: &str) -> Vec<Diagnostic> {
    let mut out: Vec<Diagnostic> = match parser::parse_source(content) {
        Ok(f) => {
            let bound = validate_generic_bounds(&f);
            if !bound.is_empty() {
                bound.iter().filter_map(|d| convert(content, d)).collect()
            } else {
                let specialized = specialize_generic_fns(&f);
                match sema::check(&specialized) {
                    Ok(_res) => Vec::new(),
                    Err(diags) => diags.iter().filter_map(|d| convert(content, d)).collect(),
                }
            }
        }
        Err(diags) => diags.iter().filter_map(|d| convert(content, d)).collect(),
    };

    // Detect 8085 target hints or run embedded static safety analyzer
    let is_8085 = content.contains("8085")
        || content.contains("std::hal")
        || content.contains("ডিজিটাল_লিখুন");
    let lines: Vec<&str> = content.lines().collect();
    for sd in analyze_document_safety(content, is_8085) {
        let end_col = lines
            .get(sd.line as usize)
            .map(|l| l.encode_utf16().count() as u32)
            .unwrap_or(1)
            .max(1);
        out.push(Diagnostic {
            range: Range {
                start: Position {
                    line: sd.line,
                    character: 0,
                },
                end: Position {
                    line: sd.line,
                    character: end_col,
                },
            },
            severity: Some(if sd.severity == 1 {
                DiagnosticSeverity::ERROR
            } else {
                DiagnosticSeverity::WARNING
            }),
            code: Some(NumberOrString::String(sd.code.to_string())),
            source: Some("aster-safety".to_string()),
            message: sd.message,
            ..Default::default()
        });
    }

    out
}

fn convert(content: &str, d: &AstDiag) -> Option<Diagnostic> {
    // Skip zero-width placeholder diagnostics (would highlight col 0).
    if d.span.start == 0 && d.span.end == 0 {
        return None;
    }
    let start = byte_to_position(content, d.span.start);
    let end = byte_to_position(content, d.span.end);
    let message = match &d.help {
        Some(h) => format!("{}\n\nhelp: {}", d.message, h),
        None => d.message.clone(),
    };
    Some(Diagnostic {
        range: Range { start, end },
        severity: Some(map_severity(d.severity)),
        source: Some("aster".to_string()),
        message,
        ..Default::default()
    })
}

fn map_severity(s: AstSev) -> DiagnosticSeverity {
    match s {
        AstSev::Error => DiagnosticSeverity::ERROR,
        AstSev::Warning => DiagnosticSeverity::WARNING,
        AstSev::Note | AstSev::Help => DiagnosticSeverity::HINT,
    }
}