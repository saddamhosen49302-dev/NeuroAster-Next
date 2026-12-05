use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum DropTarget {
    Var(String),
    Field { root: String, path: Vec<String> },
}

impl DropTarget {
    pub fn flag_name(&self) -> String {
        match self {
            DropTarget::Var(v) => format!("__aster_drop_{}", sanitize_ident(v)),
            DropTarget::Field { root, path } => {
                let joined = path
                    .iter()
                    .map(|p| sanitize_ident(p))
                    .collect::<Vec<_>>()
                    .join("_");
                format!("__aster_drop_{}_{}", sanitize_ident(root), joined)
            }
        }
    }

    pub fn c_expr(&self) -> String {
        match self {
            DropTarget::Var(v) => v.clone(),
            DropTarget::Field { root, path } => format!("{}.{}", root, path.join(".")),
        }
    }
}

fn sanitize_ident(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

#[derive(Debug, Clone)]
pub struct DropSpec {
    pub target: DropTarget,
    pub cleanup_fn: String,
    pub pass_by_ref: bool,
    pub null_after_free: bool,
}

#[derive(Debug, Default, Clone)]
pub struct DropFlagElaborator {
    specs: BTreeMap<DropTarget, DropSpec>,
    active_flags: BTreeSet<String>,
}

impl DropFlagElaborator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn track_maybe_moved(
        &mut self,
        target: DropTarget,
        cleanup_fn: impl Into<String>,
        pass_by_ref: bool,
        null_after_free: bool,
    ) {
        self.specs.insert(
            target.clone(),
            DropSpec {
                target,
                cleanup_fn: cleanup_fn.into(),
                pass_by_ref,
                null_after_free,
            },
        );
    }

    pub fn flag_for_expr(&self, c_expr: &str) -> Option<String> {
        self.specs
            .keys()
            .find(|t| t.c_expr() == c_expr)
            .map(|t| t.flag_name())
    }

    pub fn emit_init(&mut self, target: &DropTarget, indent: &str) -> String {
        if !self.specs.contains_key(target) {
            return String::new();
        }
        let flag = target.flag_name();
        self.active_flags.insert(flag.clone());
        format!("{indent}bool {flag} = true;\n")
    }

    pub fn emit_move(&self, target: &DropTarget, indent: &str) -> String {
        let mut out = String::new();
        if self.specs.contains_key(target) {
            out.push_str(&format!("{indent}{} = false;\n", target.flag_name()));
        }
        if let DropTarget::Var(root_var) = target {
            for (k, _) in &self.specs {
                if let DropTarget::Field { root, .. } = k {
                    if root == root_var {
                        out.push_str(&format!("{indent}{} = false;\n", k.flag_name()));
                    }
                }
            }
        }
        out
    }

    pub fn emit_reassign(&self, target: &DropTarget, indent: &str) -> String {
        let Some(spec) = self.specs.get(target) else {
            return String::new();
        };
        let flag = target.flag_name();
        let expr = target.c_expr();
        let call = if spec.pass_by_ref {
            format!("{}(&{})", spec.cleanup_fn, expr)
        } else {
            format!("{}({})", spec.cleanup_fn, expr)
        };
        let null_stmt = if spec.null_after_free {
            format!(" {expr} = NULL;")
        } else {
            String::new()
        };
        format!(
            "{indent}if ({flag}) {{ {call};{null_stmt} }}\n{indent}{flag} = true;\n"
        )
    }

    /// Wrap an existing cleanup statement like `free(s.buf); s.buf = NULL;` with its drop flag.
    pub fn guard_cleanup_stmt(&self, c_expr: &str, cleanup_stmt: &str) -> String {
        match self.flag_for_expr(c_expr) {
            Some(flag) => format!("if ({flag}) {{ {cleanup_stmt} {flag} = false; }}"),
            None => cleanup_stmt.to_string(),
        }
    }

    pub fn emit_cleanup(&self, targets: &[DropTarget], indent: &str) -> String {
        let mut out = String::new();
        for t in targets.iter().rev() {
            if let Some(spec) = self.specs.get(t) {
                let flag = t.flag_name();
                let expr = t.c_expr();
                let call = if spec.pass_by_ref {
                    format!("{}(&{})", spec.cleanup_fn, expr)
                } else {
                    format!("{}({})", spec.cleanup_fn, expr)
                };
                let null_stmt = if spec.null_after_free {
                    format!(" {expr} = NULL;")
                } else {
                    String::new()
                };
                out.push_str(&format!(
                    "{indent}if ({flag}) {{ {call};{null_stmt} {flag} = false; }}\n"
                ));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_cleanup_stmt_wraps_only_tracked_maybe_moved_targets() {
        let mut elab = DropFlagElaborator::new();
        let f_buf = DropTarget::Field {
            root: "pkg".into(),
            path: vec!["buf".into()],
        };
        elab.track_maybe_moved(f_buf, "free", false, true);

        let guarded = elab.guard_cleanup_stmt("pkg.buf", "free(pkg.buf); pkg.buf = NULL;");
        let unguarded = elab.guard_cleanup_stmt("pkg.other", "free(pkg.other); pkg.other = NULL;");

        assert_eq!(
            guarded,
            "if (__aster_drop_pkg_buf) { free(pkg.buf); pkg.buf = NULL; __aster_drop_pkg_buf = false; }"
        );
        assert_eq!(unguarded, "free(pkg.other); pkg.other = NULL;");
    }
}
