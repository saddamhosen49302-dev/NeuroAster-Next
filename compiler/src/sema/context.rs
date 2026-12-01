//! Scope stack with mutability, ownership, and borrow tracking.

use super::types::SemTy;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnershipState {
    Owned,
    Moved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorrowKind {
    Shared,
    Mutable,
}

#[derive(Debug, Clone)]
pub struct BorrowInfo {
    pub kind: BorrowKind,
    pub borrower: Arc<str>,
    /// Field path relative to the borrowed base variable.
    /// `None` = whole-variable borrow (conflicts with anything).
    /// `Some(vec)` = borrow of `base.field[0].field[1]...` — conflicts with
    /// another borrow iff one path is a prefix of the other.
    pub field: Option<Vec<String>>,
}

impl BorrowInfo {
    pub fn conflicts_with_field(&self, other: &Option<Vec<String>>) -> bool {
        match (&self.field, other) {
            (None, _) | (_, None) => true,
            (Some(a), Some(b)) => {
                let min_len = a.len().min(b.len());
                a[..min_len] == b[..min_len]
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct VarInfo {
    pub ty: SemTy,
    pub mutable: bool,
    pub state: OwnershipState,
    pub borrows: Vec<BorrowInfo>,
    pub is_ref: bool,
    pub ref_target: Option<Arc<str>>,
}

pub struct ScopeStack {
    scopes: Vec<HashMap<Arc<str>, VarInfo>>,
}

impl ScopeStack {
    pub fn new() -> Self {
        Self { scopes: vec![HashMap::new()] }
    }

    pub fn push(&mut self) {
        self.scopes.push(HashMap::new());
    }

    pub fn pop(&mut self) {
        if self.scopes.len() > 1 {
            if let Some(popped) = self.scopes.pop() {
                if popped.is_empty() {
                    return;
                }
                let names: std::collections::HashSet<Arc<str>> = popped.keys().cloned().collect();
                for scope in self.scopes.iter_mut() {
                    for info in scope.values_mut() {
                        if !info.borrows.is_empty() {
                            info.borrows.retain(|b| !names.contains(&b.borrower));
                        }
                    }
                }
            }
        }
    }

    pub fn insert(&mut self, name: impl Into<Arc<str>>, info: VarInfo) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.into(), info);
        }
    }

    pub fn lookup(&self, name: &str) -> Option<&VarInfo> {
        for scope in self.scopes.iter().rev() {
            if let Some(info) = scope.get(name) {
                return Some(info);
            }
        }
        None
    }

    pub fn lookup_mut(&mut self, name: &str) -> Option<&mut VarInfo> {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(info) = scope.get_mut(name) {
                return Some(info);
            }
        }
        None
    }

    // ============ Step 3 (NLL) additions ============

    pub fn active_borrowers(&self) -> Vec<(Arc<str>, Arc<str>)> {
        let mut out = Vec::new();
        for scope in &self.scopes {
            for (name, info) in scope {
                for b in &info.borrows {
                    out.push((Arc::clone(name), Arc::clone(&b.borrower)));
                }
            }
        }
        out
    }

    pub fn current_depth(&self) -> usize {
        self.scopes.len() - 1
    }

    pub fn depth_of(&self, name: &str) -> Option<usize> {
        for (i, scope) in self.scopes.iter().enumerate().rev() {
            if scope.contains_key(name) {
                return Some(i);
            }
        }
        None
    }

    // ============ Step 4 (multi-borrower) additions ============

    pub fn release_borrow(&mut self, target: &str, borrower: &str) {
        if let Some(info) = self.lookup_mut(target) {
            info.borrows.retain(|b| b.borrower.as_ref() != borrower);
        }
    }

    pub fn has_any_borrow(&self, target: &str) -> bool {
        self.lookup(target).is_some_and(|i| !i.borrows.is_empty())
    }

    pub fn has_mutable_borrow(&self, target: &str) -> bool {
        self.lookup(target).is_some_and(|i| {
            i.borrows.iter().any(|b| b.kind == BorrowKind::Mutable)
        })
    }
}

impl Default for ScopeStack {
    fn default() -> Self {
        Self::new()
    }
}
