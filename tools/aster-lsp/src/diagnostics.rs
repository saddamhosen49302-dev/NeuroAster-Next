//! Diagnostics pipeline for LSP: content -> LSP diagnostics.
//!
//! Session 2 MVP: single-file analysis via parse_source (no multi-file
//! `mod foo;` resolution). Multi-file routing is session 3+.
//! Diagnostics with dummy span (start==0, end==0) are suppressed to avoid
//! spurious markers at file start.

use aster_compiler::codegen::{specialize_generic_fns, validate_generic_bounds};
use aster_compiler::diagnostics::{Diagnostic as AstDiag, Severity as AstSev};
use aster_compiler::parser;
use aster_compiler::sema;
use tower_lsp::lsp_types::{Diagnostic, DiagnosticSeverity, Range};

use crate::position::byte_to_position;

pub fn check_content(content: &str) -> Vec<Diagnostic> {
    let file = match parser::parse_source(content) {
        Ok(f) => f,
        Err(diags) => return diags.iter().filter_map(|d| convert(content, d)).collect(),
    };
    let bound = validate_generic_bounds(&file);
    if !bound.is_empty() {
        return bound.iter().filter_map(|d| convert(content, d)).collect();
    }
    let file = specialize_generic_fns(&file);
    match sema::check(&file) {
        Ok(_res) => Vec::new(),
        Err(diags) => diags.iter().filter_map(|d| convert(content, d)).collect(),
    }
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
