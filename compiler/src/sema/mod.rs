//! Semantic analysis: name resolution and basic type checking.

mod checker;
mod context;
mod helpers;
mod types;

#[cfg(test)]
mod tests;

pub use context::ScopeStack;
pub use types::SemTy;

use crate::ast::File;
use crate::diagnostics::{Collector, Diagnostic};
use std::collections::HashMap;

pub(crate) use checker::Checker;

/// Result of a successful semantic check.
#[derive(Debug)]
pub struct CheckResult {
    /// Resolved type for every top-level item.
    pub globals: HashMap<String, SemTy>,
    /// Non-fatal diagnostics (warnings).
    pub diagnostics: Vec<Diagnostic>,
    /// Per-function variables/field paths (`x` or `s.field`) that reach `MaybeMoved`.
    pub drop_flags: HashMap<String, Vec<String>>,
}

/// Check a parsed file.
///
/// Returns `Ok(CheckResult)` if the file is semantically valid, or
/// `Err(diagnostics)` if any error-severity diagnostic was produced.
pub fn check(file: &File) -> Result<CheckResult, Vec<Diagnostic>> {
    let mut collector = Collector::new();
    let mut checker = Checker::new();
    checker.collect_items(file, &mut collector);
    checker.validate_uses(file, &mut collector);
    checker.check_fns(file, &mut collector);

    let drop_flags = checker.take_drop_flags();
    let globals = checker.into_globals();
    if collector.has_errors() {
        Err(collector.into_diagnostics())
    } else {
        Ok(CheckResult {
            globals,
            diagnostics: collector.into_diagnostics(),
            drop_flags,
        })
    }
}
