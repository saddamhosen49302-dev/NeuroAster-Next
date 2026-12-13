//! Semantic analysis: name resolution and basic type checking.

mod checker;
mod context;
mod helpers;
mod types;
pub mod thread_safety;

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
    crate::ast_cfg_adapter::verify_file_nll(file, &mut collector);
    crate::sema::thread_safety::verify_file_thread_safety(file, &mut collector);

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

#[cfg(test)]
mod mutex_branch_merge_tests {

    #[test]
    fn mutex_diverging_then_branch_does_not_false_deadlock_else_branch() {
        let src = r#"
fn early_return_locked(flag: bool) {
    let m = mutex_new();
    if flag {
        mutex_lock(m);
        mutex_unlock(m);
        mutex_free(m);
        return;
    } else {
        mutex_lock(m);
        mutex_unlock(m);
    }
    mutex_free(m);
}
"#;
        let file = crate::parser::parse_source(src).expect("parse_source failed");
        let diags = match crate::sema::check(&file) {
            Ok(chk) => chk.diagnostics,
            Err(errs) => errs,
        };
        let mutex_errs: Vec<_> = diags
            .iter()
            .filter(|d| d.message.contains("mutex") || d.message.contains("deadlock"))
            .collect();
        assert!(
            mutex_errs.is_empty(),
            "expected no false deadlock/mutex diagnostic across mutually exclusive branches, got: {:?}",
            mutex_errs
        );
    }

    #[test]
    fn mutex_freed_only_in_one_branch_still_reports_unfreed_on_other_path() {
        let src = r#"
fn partial_free(flag: bool) {
    let m = mutex_new();
    if flag {
        mutex_free(m);
    }
}
"#;
        let file = crate::parser::parse_source(src).expect("parse_source failed");
        let diags = match crate::sema::check(&file) {
            Ok(chk) => chk.diagnostics,
            Err(errs) => errs,
        };
        assert!(
            diags.iter().any(|d| d.message.contains("must be freed with `mutex_free()`")),
            "expected unfreed mutex error when `mutex_free` is only called in one branch, got: {:?}",
            diags
        );
    }
}



