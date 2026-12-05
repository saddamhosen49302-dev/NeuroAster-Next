//! Scope stack with mutability, ownership, and borrow tracking.

use super::types::SemTy;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnershipState {
    Owned,
    MaybeMoved,
    Moved,
}

impl OwnershipState {
    pub fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::Owned, Self::Owned) => Self::Owned,
            (Self::Moved, Self::Moved) => Self::Moved,
            _ => Self::MaybeMoved,
        }
    }

    pub fn is_moved_or_maybe(self) -> bool {
        matches!(self, Self::Moved | Self::MaybeMoved)
    }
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
    pub field_states: HashMap<Arc<str>, OwnershipState>,
    pub borrows: Vec<BorrowInfo>,
    pub is_ref: bool,
    pub ref_target: Option<Arc<str>>,
}

impl VarInfo {
    pub fn field_state(&self, field: &str) -> OwnershipState {
        self.field_states.get(field).copied().unwrap_or(self.state)
    }

    pub fn mark_field_moved(&mut self, field: &str) {
        self.field_states.insert(Arc::from(field), OwnershipState::Moved);
        if self.state == OwnershipState::Owned {
            self.state = OwnershipState::MaybeMoved;
        }
    }

    pub fn mark_field_owned(&mut self, field: &str) {
        self.field_states.insert(Arc::from(field), OwnershipState::Owned);
        let any_moved = self.field_states.values().any(|s| s.is_moved_or_maybe());
        if !any_moved && self.state == OwnershipState::MaybeMoved {
            self.state = OwnershipState::Owned;
        }
    }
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

    pub fn snapshot_ownership_states(&self) -> HashMap<Arc<str>, OwnershipState> {
        let mut snap = HashMap::new();
        for scope in &self.scopes {
            for (k, v) in scope {
                snap.insert(Arc::clone(k), v.state);
            }
        }
        snap
    }

    pub fn apply_merged_ownership_states(
        &mut self,
        pre: &HashMap<Arc<str>, OwnershipState>,
        then_state: Option<&HashMap<Arc<str>, OwnershipState>>,
        else_state: Option<&HashMap<Arc<str>, OwnershipState>>,
        has_else: bool,
    ) {
        for scope in self.scopes.iter_mut() {
            for (k, v) in scope.iter_mut() {
                let base = pre.get(k).copied().unwrap_or(v.state);
                let merged = match (then_state, else_state) {
                    (Some(t), Some(e)) => {
                        let ts = t.get(k).copied().unwrap_or(base);
                        let es = e.get(k).copied().unwrap_or(base);
                        ts.merge(es)
                    }
                    (Some(t), None) => {
                        let ts = t.get(k).copied().unwrap_or(base);
                        if has_else { ts } else { ts.merge(base) }
                    }
                    (None, Some(e)) => e.get(k).copied().unwrap_or(base),
                    (None, None) => base,
                };
                v.state = merged;
            }
        }
    }

    pub fn snapshot_field_states(&self) -> HashMap<Arc<str>, HashMap<Arc<str>, OwnershipState>> {
        let mut snap = HashMap::new();
        for scope in &self.scopes {
            for (k, v) in scope {
                if !v.field_states.is_empty() {
                    snap.insert(Arc::clone(k), v.field_states.clone());
                }
            }
        }
        snap
    }

    pub fn apply_merged_field_states(
        &mut self,
        pre: &HashMap<Arc<str>, HashMap<Arc<str>, OwnershipState>>,
        then_state: Option<&HashMap<Arc<str>, HashMap<Arc<str>, OwnershipState>>>,
        else_state: Option<&HashMap<Arc<str>, HashMap<Arc<str>, OwnershipState>>>,
        has_else: bool,
    ) {
        for scope in self.scopes.iter_mut() {
            for (k, v) in scope.iter_mut() {
                let empty_map: HashMap<Arc<str>, OwnershipState> = HashMap::new();
                let base_fields = pre.get(k).unwrap_or(&empty_map);
                let mut field_keys: std::collections::HashSet<Arc<str>> = std::collections::HashSet::new();
                for fk in base_fields.keys() { field_keys.insert(Arc::clone(fk)); }
                for fk in v.field_states.keys() { field_keys.insert(Arc::clone(fk)); }
                if let Some(t) = then_state { if let Some(tm) = t.get(k) { for fk in tm.keys() { field_keys.insert(Arc::clone(fk)); } } }
                if let Some(e) = else_state { if let Some(em) = e.get(k) { for fk in em.keys() { field_keys.insert(Arc::clone(fk)); } } }
                if field_keys.is_empty() { continue; }
                for fk in field_keys {
                    let base_fs = base_fields.get(&fk).copied().unwrap_or(OwnershipState::Owned);
                    let merged_fs = match (then_state, else_state) {
                        (Some(t), Some(e)) => {
                            let ts = t.get(k).and_then(|m| m.get(&fk)).copied().unwrap_or(base_fs);
                            let es = e.get(k).and_then(|m| m.get(&fk)).copied().unwrap_or(base_fs);
                            ts.merge(es)
                        },
                        (Some(t), None) => {
                            let ts = t.get(k).and_then(|m| m.get(&fk)).copied().unwrap_or(base_fs);
                            if has_else { ts } else { ts.merge(base_fs) }
                        },
                        (None, Some(e)) => {
                            let es = e.get(k).and_then(|m| m.get(&fk)).copied().unwrap_or(base_fs);
                            if has_else { es } else { es.merge(base_fs) }
                        },
                        (None, None) => base_fs,
                    };
                    v.field_states.insert(fk, merged_fs);
                }
                let any_moved = v.field_states.values().any(|s| s.is_moved_or_maybe());
                if any_moved && v.state == OwnershipState::Owned {
                    v.state = OwnershipState::MaybeMoved;
                }
            }
        }
    }
    pub fn apply_loop_ownership_states(
        &mut self,
        pre: &HashMap<Arc<str>, OwnershipState>,
        break_snaps: &[HashMap<Arc<str>, OwnershipState>],
    ) {
        let fallthrough_snap = self.snapshot_ownership_states();
        for scope in self.scopes.iter_mut() {
            for (k, v) in scope.iter_mut() {
                let base = pre.get(k).copied().unwrap_or(v.state);
                let mut combined = fallthrough_snap.get(k).copied().unwrap_or(base);
                for bsnap in break_snaps {
                    let bstate = bsnap.get(k).copied().unwrap_or(combined);
                    combined = combined.merge(bstate);
                }
                v.state = base.merge(combined);
            }
        }
    }
}

impl Default for ScopeStack {
    fn default() -> Self {
        Self::new()
    }
}


