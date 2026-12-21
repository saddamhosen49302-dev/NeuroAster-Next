use std::collections::HashSet;

pub type BlockId = usize;
pub type VarId = String;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Projection {
    Field(String),
    Index,
    Deref,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Place {
    pub root: VarId,
    pub projections: Vec<Projection>,
}

impl Place {
    pub fn from_path(path: impl AsRef<str>) -> Self { let mut parts = path.as_ref().split('.'); let mut p = Self::from_var(parts.next().unwrap_or("")); for seg in parts { if !seg.is_empty() { p = p.with_field(seg); } } p }
    pub fn from_var(name: impl Into<String>) -> Self {
        Self {
            root: name.into(),
            projections: Vec::new(),
        }
    }

    pub fn with_field(mut self, field: impl Into<String>) -> Self {
        self.projections.push(Projection::Field(field.into()));
        self
    }

    pub fn with_index(mut self) -> Self {
        self.projections.push(Projection::Index);
        self
    }

    pub fn with_deref(mut self) -> Self {
        self.projections.push(Projection::Deref);
        self
    }

    pub fn is_prefix_of(&self, other: &Place) -> bool {
        if self.root != other.root {
            return false;
        }
        if self.projections.len() > other.projections.len() {
            return false;
        }
        self.projections
            .iter()
            .zip(other.projections.iter())
            .all(|(a, b)| a == b)
    }

    pub fn overlaps(&self, other: &Place) -> bool {
        self.is_prefix_of(other) || other.is_prefix_of(self)
    }
}

impl From<&str> for Place {
    fn from(s: &str) -> Self {
        Place::from_var(s)
    }
}

impl From<String> for Place {
    fn from(s: String) -> Self {
        Place::from_var(s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BorrowKind {
    Shared,  // &x / &p.field
    Mutable, // &mut x / &mut p.field
}

#[derive(Debug, Clone)]
pub enum Statement {
    Assign(Place),
    Move(Place),
    Borrow {
        target: Place,
        source: Place,
        kind: BorrowKind,
    },
    Use(Place),
    Mutate(Place),
    Drop(Place),
}

#[derive(Debug, Clone)]
pub enum Terminator {
    Goto(BlockId),
    Branch { cond: VarId, true_bb: BlockId, false_bb: BlockId },
    Return,
}

#[derive(Debug, Clone)]
pub struct BasicBlock {
    pub id: BlockId,
    pub statements: Vec<Statement>,
    pub terminator: Terminator,
}

pub struct ControlFlowGraph {
    pub blocks: Vec<BasicBlock>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ActiveLoan {
    pub borrower: Place,
    pub owner: Place,
    pub kind: BorrowKind,
}

impl ControlFlowGraph {
    pub fn new() -> Self {
        Self { blocks: Vec::new() }
    }

    pub fn add_block(&mut self, statements: Vec<Statement>, terminator: Terminator) -> BlockId {
        let id = self.blocks.len();
        self.blocks.push(BasicBlock { id, statements, terminator });
        id
    }

    fn successors(&self, bb_id: BlockId) -> Vec<BlockId> {
        let mut succs = Vec::new();
        if let Some(bb) = self.blocks.get(bb_id) {
            match &bb.terminator {
                Terminator::Goto(target) => {
                    if *target < self.blocks.len() {
                        succs.push(*target);
                    }
                }
                Terminator::Branch { true_bb, false_bb, .. } => {
                    if *true_bb < self.blocks.len() {
                        succs.push(*true_bb);
                    }
                    if *false_bb < self.blocks.len() && !succs.contains(false_bb) {
                        succs.push(*false_bb);
                    }
                }
                Terminator::Return => {}
            }
        }
        succs
    }

    fn predecessors(&self) -> Vec<Vec<BlockId>> {
        let n = self.blocks.len();
        let mut preds = vec![Vec::new(); n];
        for bb in &self.blocks {
            for succ in self.successors(bb.id) {
                if !preds[succ].contains(&bb.id) {
                    preds[succ].push(bb.id);
                }
            }
        }
        preds
    }

    pub fn compute_liveness(&self) -> (Vec<HashSet<Place>>, Vec<HashSet<Place>>) {
        let n = self.blocks.len();
        let mut live_in = vec![HashSet::new(); n];
        let mut live_out = vec![HashSet::new(); n];

        let mut changed = true;
        while changed {
            changed = false;
            for bb_id in (0..n).rev() {
                let bb = &self.blocks[bb_id];
                let mut new_out = HashSet::new();
                match &bb.terminator {
                    Terminator::Goto(target) => {
                        if *target < n {
                            new_out.extend(live_in[*target].clone());
                        }
                    }
                    Terminator::Branch { cond, true_bb, false_bb } => {
                        if *true_bb < n {
                            new_out.extend(live_in[*true_bb].clone());
                        }
                        if *false_bb < n {
                            new_out.extend(live_in[*false_bb].clone());
                        }
                        new_out.insert(Place::from_var(cond.clone()));
                    }
                    Terminator::Return => {}
                }

                let mut current_live = new_out.clone();
                for stmt in bb.statements.iter().rev() {
                    match stmt {
                        Statement::Assign(place) => {
                            current_live.remove(place);
                        }
                        Statement::Move(place) => {
                            current_live.insert(place.clone());
                        }
                        Statement::Borrow { target, source, .. } => {
                            current_live.remove(target);
                            current_live.insert(source.clone());
                        }
                        Statement::Use(place) | Statement::Mutate(place) | Statement::Drop(place) => {
                            current_live.insert(place.clone());
                        }
                    }
                }

                if new_out != live_out[bb_id] || current_live != live_in[bb_id] {
                    live_out[bb_id] = new_out;
                    live_in[bb_id] = current_live;
                    changed = true;
                }
            }
        }
        (live_in, live_out)
    }

    fn propagate_loans_across_blocks(
        &self,
        live_in: &[HashSet<Place>],
        live_out: &[HashSet<Place>],
    ) -> Vec<Vec<ActiveLoan>> {
        let n = self.blocks.len();
        let preds = self.predecessors();
        let mut block_entry_loans: Vec<Vec<ActiveLoan>> = vec![Vec::new(); n];
        let mut block_exit_loans: Vec<Vec<ActiveLoan>> = vec![Vec::new(); n];

        let mut changed = true;
        while changed {
            changed = false;
            for bb_id in 0..n {
                let mut entry_set: Vec<ActiveLoan> = if preds[bb_id].is_empty() {
                    Vec::new()
                } else {
                    let first_pred = preds[bb_id][0];
                    block_exit_loans[first_pred]
                        .iter()
                        .filter(|loan| {
                            preds[bb_id][1..].iter().all(|p| block_exit_loans[*p].contains(loan))
                        })
                        .cloned()
                        .collect()
                };

                entry_set.retain(|loan| live_in[bb_id].contains(&loan.borrower));

                let mut current_loans = entry_set.clone();
                let bb = &self.blocks[bb_id];

                let mut live_after_stmt = vec![HashSet::new(); bb.statements.len()];
                let mut running_live = live_out[bb.id].clone();
                for (idx, stmt) in bb.statements.iter().enumerate().rev() {
                    live_after_stmt[idx] = running_live.clone();
                    match stmt {
                        Statement::Assign(p) => { running_live.remove(p); }
                        Statement::Move(p) => { running_live.insert(p.clone()); }
                        Statement::Borrow { target, source, .. } => {
                            running_live.remove(target);
                            running_live.insert(source.clone());
                        }
                        Statement::Use(p) | Statement::Mutate(p) | Statement::Drop(p) => {
                            running_live.insert(p.clone());
                        }
                    }
                }

                for (idx, stmt) in bb.statements.iter().enumerate() {
                    let live_now = &live_after_stmt[idx];
                    current_loans.retain(|loan| live_now.contains(&loan.borrower));

                    if let Statement::Borrow { target, source, kind } = stmt {
                        let conflict = current_loans.iter().any(|loan| {
                            loan.owner.overlaps(source)
                                && (*kind == BorrowKind::Mutable || loan.kind == BorrowKind::Mutable)
                        });
                        if !conflict {
                            current_loans.push(ActiveLoan {
                                borrower: target.clone(),
                                owner: source.clone(),
                                kind: kind.clone(),
                            });
                        }
                    }
                }

                current_loans.retain(|loan| live_out[bb_id].contains(&loan.borrower));

                if entry_set != block_entry_loans[bb_id] || current_loans != block_exit_loans[bb_id] {
                    block_entry_loans[bb_id] = entry_set;
                    block_exit_loans[bb_id] = current_loans;
                    changed = true;
                }
            }
        }

        block_entry_loans
    }

    fn propagate_moved_across_blocks(&self) -> Vec<Vec<Place>> {
        let n = self.blocks.len();
        let preds = self.predecessors();
        let mut entry_m: Vec<Vec<Place>> = vec![Vec::new(); n];
        let mut exit_m: Vec<Vec<Place>> = vec![Vec::new(); n];
        let mut changed = true;
        while changed {
            changed = false;
            for bb_id in 0..n {
                let entry_set: Vec<Place> = if preds[bb_id].is_empty() { Vec::new() } else {
                    let fp = preds[bb_id][0];
                    exit_m[fp].iter().filter(|m| preds[bb_id][1..].iter().all(|p| exit_m[*p].iter().any(|pm| pm.is_prefix_of(m) || m.is_prefix_of(pm)))).cloned().collect()
                };
                let mut cur = entry_set.clone();
                for stmt in &self.blocks[bb_id].statements {
                    match stmt {
                        Statement::Move(pl) | Statement::Drop(pl) => { if !cur.iter().any(|m| m.is_prefix_of(pl)) { cur.push(pl.clone()); } }
                        Statement::Assign(pl) | Statement::Mutate(pl) => { cur.retain(|m| !pl.is_prefix_of(m)); }
                        _ => {}
                    }
                }
                if entry_set != entry_m[bb_id] || cur != exit_m[bb_id] { entry_m[bb_id] = entry_set; exit_m[bb_id] = cur; changed = true; }
            }
        }
        entry_m
    }

    pub fn check_borrows_with_pins(&self, pinned_places: &[Place]) -> Result<(), String> {
        for bb in &self.blocks {
            for stmt in &bb.statements {
                if let Statement::Move(place) = stmt {
                    if pinned_places.iter().any(|p| p.overlaps(place)) {
                        return Err(format!(
                            "[Pin Error] Block #{}: E0710: cannot move out of pinned value '{:?}'",
                            bb.id, place
                        ));
                    }
                }
            }
        }
        self.check_borrows()
    }
    pub fn check_borrows(&self) -> Result<(), String> {
        let (live_in, live_out) = self.compute_liveness();
        let block_entry_loans = self.propagate_loans_across_blocks(&live_in, &live_out);
        let block_entry_moved = self.propagate_moved_across_blocks();
        for bb in &self.blocks {
            let mut moved_places: Vec<Place> = block_entry_moved[bb.id].clone();
            let mut dropped_places: Vec<Place> = Vec::new();
            let mut live_after_stmt = vec![HashSet::new(); bb.statements.len()];
            let mut running_live = live_out[bb.id].clone();
            for (idx, stmt) in bb.statements.iter().enumerate().rev() {
                live_after_stmt[idx] = running_live.clone();
                match stmt {
                    Statement::Assign(p) => { running_live.remove(p); }
                    Statement::Move(p) | Statement::Drop(p) => { running_live.insert(p.clone()); }
                    Statement::Borrow { target, source, .. } => { running_live.remove(target); running_live.insert(source.clone()); }
                    Statement::Use(p) | Statement::Mutate(p) => { running_live.insert(p.clone()); }
                }
            }
            let mut active_loans: Vec<ActiveLoan> = block_entry_loans[bb.id].iter().filter(|l| live_in[bb.id].iter().any(|p| l.borrower.overlaps(p))).cloned().collect();
            for (idx, stmt) in bb.statements.iter().enumerate() {
                let live_now = &live_after_stmt[idx];
                active_loans.retain(|l| live_now.iter().any(|p| l.borrower.overlaps(p)));
                match stmt {
                    Statement::Borrow { target, source, kind } => {
                        if let Some(m) = moved_places.iter().find(|m| m.overlaps(source)) { return Err(format!("[Move Error] Block #{}: cannot borrow '{:?}' after '{:?}' was moved", bb.id, source, m)); }
                        for l in &active_loans { if l.owner.overlaps(source) && (*kind == BorrowKind::Mutable || l.kind == BorrowKind::Mutable) { return Err(format!("[Borrow Error] Block #{}: '{:?}' overlaps active loan by '{:?}' ({:?})", bb.id, source, l.borrower, l.kind)); } }
                        active_loans.push(ActiveLoan { borrower: target.clone(), owner: source.clone(), kind: kind.clone() });
                    }
                    Statement::Drop(place) => {
                        if let Some(m) = moved_places.iter().find(|m| m.overlaps(place)) { return Err(format!("[Move Error] Block #{}: value '{:?}' already moved ('{:?}')", bb.id, place, m)); }
                        if let Some(l) = active_loans.iter().find(|l| l.owner.overlaps(place)) { return Err(format!("[Move Error] Block #{}: cannot drop '{:?}' while borrowed by '{:?}'", bb.id, place, l.borrower)); }
                        moved_places.push(place.clone());
                        dropped_places.push(place.clone());
                    }
                    Statement::Move(place) => {
                        if let Some(m) = moved_places.iter().find(|m| m.overlaps(place)) { return Err(format!("[Move Error] Block #{}: value '{:?}' already moved ('{:?}')", bb.id, place, m)); }
                        if let Some(l) = active_loans.iter().find(|l| l.owner.overlaps(place)) { return Err(format!("[Move Error] Block #{}: cannot move '{:?}' while borrowed by '{:?}'", bb.id, place, l.borrower)); }
                        moved_places.push(place.clone());
                    }
                    Statement::Mutate(place) => {
                        if let Some(d) = dropped_places.iter().find(|d| d.overlaps(place)) { return Err(format!("[Drop Error] Block #{}: cannot assign to '{:?}' after '{:?}' was dropped/moved", bb.id, place, d)); }
                        if let Some(l) = active_loans.iter().find(|l| l.owner.overlaps(place)) { return Err(format!("[Mutation Error] Block #{}: cannot mutate '{:?}' while '{:?}' is active", bb.id, place, l.borrower)); }
                        moved_places.retain(|m| !place.is_prefix_of(m));
                    }
                    Statement::Use(place) => {
                        if let Some(m) = moved_places.iter().find(|m| m.overlaps(place)) { return Err(format!("[Use After Move Error] Block #{}: cannot use '{:?}' after '{:?}' was moved", bb.id, place, m)); }
                        if let Some(l) = active_loans.iter().find(|l| l.owner.overlaps(place) && l.kind == BorrowKind::Mutable) { return Err(format!("[Read Error] Block #{}: cannot read '{:?}' while mutable borrow '{:?}' is active", bb.id, place, l.borrower)); }
                    }
                    Statement::Assign(place) => {
                        if let Some(d) = dropped_places.iter().find(|d| d.overlaps(place)) { return Err(format!("[Drop Error] Block #{}: cannot assign to '{:?}' after '{:?}' was dropped/moved", bb.id, place, d)); }
                        moved_places.retain(|m| !place.is_prefix_of(m));
                    }
                }
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_nll_early_release() {
        let mut cfg = ControlFlowGraph::new();
        cfg.add_block(
            vec![
                Statement::Assign("x".into()),
                Statement::Borrow {
                    target: "r".into(),
                    source: "x".into(),
                    kind: BorrowKind::Mutable,
                },
                Statement::Use("r".into()),
                Statement::Mutate("x".into()),
                Statement::Use("x".into()),
            ],
            Terminator::Return,
        );
        assert!(cfg.check_borrows().is_ok());
    }

    #[test]
    fn test_nll_conflict_detected() {
        let mut cfg = ControlFlowGraph::new();
        cfg.add_block(
            vec![
                Statement::Assign("x".into()),
                Statement::Borrow {
                    target: "r".into(),
                    source: "x".into(),
                    kind: BorrowKind::Mutable,
                },
                Statement::Mutate("x".into()),
                Statement::Use("r".into()),
            ],
            Terminator::Return,
        );
        assert!(cfg.check_borrows().is_err());
    }

    #[test]
    fn test_cross_block_loan_propagation_conflict() {
        let mut cfg = ControlFlowGraph::new();
        let bb0 = cfg.add_block(
            vec![
                Statement::Assign("x".into()),
                Statement::Borrow {
                    target: "r".into(),
                    source: "x".into(),
                    kind: BorrowKind::Mutable,
                },
            ],
            Terminator::Goto(1),
        );
        let bb1 = cfg.add_block(
            vec![
                Statement::Mutate("x".into()),
                Statement::Use("r".into()),
            ],
            Terminator::Return,
        );
        cfg.blocks[bb0].terminator = Terminator::Goto(bb1);
        assert!(cfg.check_borrows().is_err());
    }

    #[test]
    fn test_disjoint_struct_fields_allowed() {
        let mut cfg = ControlFlowGraph::new();
        let p_x = Place::from_var("p").with_field("x");
        let p_y = Place::from_var("p").with_field("y");
        cfg.add_block(
            vec![
                Statement::Assign("p".into()),
                Statement::Borrow {
                    target: "rx".into(),
                    source: p_x,
                    kind: BorrowKind::Mutable,
                },
                Statement::Borrow {
                    target: "ry".into(),
                    source: p_y,
                    kind: BorrowKind::Mutable,
                },
                Statement::Use("rx".into()),
                Statement::Use("ry".into()),
            ],
            Terminator::Return,
        );
        assert!(cfg.check_borrows().is_ok());
    }

    #[test]
    fn test_overlapping_field_and_root_conflict() {
        let mut cfg = ControlFlowGraph::new();
        let p_x = Place::from_var("p").with_field("x");
        cfg.add_block(
            vec![
                Statement::Assign("p".into()),
                Statement::Borrow {
                    target: "rx".into(),
                    source: p_x,
                    kind: BorrowKind::Mutable,
                },
                Statement::Mutate("p".into()),
                Statement::Use("rx".into()),
            ],
            Terminator::Return,
        );
        assert!(cfg.check_borrows().is_err());
    }

    #[test]
    fn test_move_and_use_after_move_detected() {
        let mut cfg = ControlFlowGraph::new();
        cfg.add_block(
            vec![
                Statement::Assign("val".into()),
                Statement::Move("val".into()),
                Statement::Use("val".into()),
            ],
            Terminator::Return,
        );
        assert!(cfg.check_borrows().is_err());
    }

    #[test]
    fn test_reassign_restores_moved_place() {
        let mut cfg = ControlFlowGraph::new();
        cfg.add_block(
            vec![
                Statement::Assign("val".into()),
                Statement::Move("val".into()),
                Statement::Assign("val".into()),
                Statement::Use("val".into()),
            ],
            Terminator::Return,
        );
        assert!(cfg.check_borrows().is_ok());
    }
}
// ============================================================================
// Explicit Lifetime ('a, 'b: 'a, 'static) & Struct/Return Outlives Verifier
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Region(pub String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlivesConstraint {
    /// যাচাই করে `sup` অঞ্চলটি `sub` অঞ্চলকে কভার করতে পারে কি না (`'sup: 'sub`)
    pub sup: Region,
    pub sub: Region,
    pub reason: String,
}

#[derive(Debug, Clone, Default)]
pub struct LifetimeContext {
    pub param_regions: std::collections::HashMap<String, Region>,
    pub return_region: Option<Region>,
    pub place_regions: std::collections::HashMap<Place, Region>,
    pub bounds: Vec<OutlivesConstraint>,
    pub local_owners: std::collections::HashSet<String>,
}

impl LifetimeContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_local(&mut self, var: impl Into<String>) {
        self.local_owners.insert(var.into());
    }

    pub fn bind_param_lifetime(&mut self, param: impl Into<String>, lt: impl Into<String>) {
        self.param_regions.insert(param.into(), Region(lt.into()));
    }

    pub fn set_return_lifetime(&mut self, lt: impl Into<String>) {
        self.return_region = Some(Region(lt.into()));
    }

    pub fn bind_place_lifetime(&mut self, place: Place, lt: impl Into<String>) {
        self.place_regions.insert(place, Region(lt.into()));
    }

    pub fn add_outlives(&mut self, sup: impl Into<String>, sub: impl Into<String>, reason: impl Into<String>) {
        self.bounds.push(OutlivesConstraint {
            sup: Region(sup.into()),
            sub: Region(sub.into()),
            reason: reason.into(),
        });
    }

    /// যাচাই করে `sup` অঞ্চলটি `sub` অঞ্চলকে কভার করতে পারে কি না (`'sup: 'sub`)
    pub fn satisfies_outlives(&self, sup: &Region, sub: &Region) -> bool {
        if sup == sub || sup.0 == "'static" {
            return true;
        }
        let mut visited = std::collections::HashSet::new();
        let mut queue = vec![sup.clone()];
        while let Some(curr) = queue.pop() {
            if &curr == sub {
                return true;
            }
            if visited.insert(curr.clone()) {
                for c in &self.bounds {
                    if &c.sup == &curr {
                        queue.push(c.sub.clone());
                    }
                }
            }
        }
        false
    }

    /// à¦¸à§à¦Ÿà§à¦°à¦¾à¦•à§à¦Ÿ à¦«à¦¿à¦²à§à¦¡à§‡ à¦°à§‡à¦«à¦¾à¦°à§‡à¦¨à§à¦¸ à¦¥à¦¾à¦•à¦²à§‡ à¦¸à§à¦Ÿà§à¦°à¦¾à¦•à§à¦Ÿ à¦¡à¦¿à¦•à§à¦²à¦¾à¦°à§‡à¦¶à¦¨à§‡ à¦¸à§‡à¦‡ à¦²à¦¾à¦‡à¦«à¦Ÿà¦¾à¦‡à¦® à¦ªà§à¦¯à¦¾à¦°à¦¾à¦®à¦¿à¦Ÿà¦¾à¦° à¦˜à§‹à¦·à¦¿à¦¤ à¦†à¦›à§‡ à¦•à¦¿ à¦¨à¦¾ à¦¯à¦¾à¦šà¦¾à¦‡
    pub fn validate_struct_lifetimes(
        struct_name: &str,
        declared_lifetimes: &[String],
        field_ref_lifetimes: &[(String, Option<String>)],
    ) -> Result<(), String> {
        let declared: std::collections::HashSet<String> = declared_lifetimes
            .iter()
            .map(|s| if s.starts_with('\'') { s.clone() } else { format!("'{}", s) })
            .collect();
        for (field_name, ref_lt) in field_ref_lifetimes {
            match ref_lt {
                None => {
                    return Err(format!(
                        "[Lifetime Error] struct `{}` field `{}` is a reference without a lifetime specifier (try `struct {}<'a>`)",
                        struct_name, field_name, struct_name
                    ));
                }
                Some(raw_lt) => {
                    let lt = if raw_lt.starts_with('\'') {
                        raw_lt.clone()
                    } else {
                        format!("'{}", raw_lt)
                    };
                    if lt != "'static" && !declared.contains(&lt) {
                        return Err(format!(
                            "[Lifetime Error] undeclared lifetime `{}` on field `{}` of struct `{}`",
                            lt, field_name, struct_name
                        ));
                    }
                }
            }
        }
        Ok(())
    }
    pub fn verify_return_place(&self, returned: &Place, provenance_owners: &[Place]) -> Result<(), String> {
        let Some(ret_region) = &self.return_region else {
            return Ok(());
        };

        for owner in provenance_owners {
            let root = owner.root.as_str();
            if self.local_owners.contains(root) && !self.param_regions.contains_key(root) {
                return Err(format!(
                    "[Lifetime Error] cannot return value referencing local variable `{}` as `{}`",
                    root, ret_region.0
                ));
            }
            if let Some(owner_region) = self.param_regions.get(root) {
                if !self.satisfies_outlives(owner_region, ret_region) {
                    return Err(format!(
                        "[Lifetime Error] parameter `{}` has lifetime `{}` which does not outlive return lifetime `{}`",
                        root, owner_region.0, ret_region.0
                    ));
                }
            }
        }

        if let Some(place_reg) = self.place_regions.get(returned) {
            if !self.satisfies_outlives(place_reg, ret_region) {
                return Err(format!(
                    "[Lifetime Error] struct `{:?}` carries lifetime `{}` which is shorter than `{}`",
                    returned, place_reg.0, ret_region.0
                ));
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod explicit_lifetime_tests {
    use super::*;

    #[test]
    fn lifetime_return_matching_param_ok() {
        let mut ctx = LifetimeContext::new();
        ctx.bind_param_lifetime("x", "'a");
        ctx.set_return_lifetime("'a");
        assert!(ctx.verify_return_place(&Place::from_var("ret"), &[Place::from_var("x")]).is_ok());
    }

    #[test]
    fn lifetime_return_outlives_bound_ok() {
        let mut ctx = LifetimeContext::new();
        ctx.bind_param_lifetime("x", "'a");
        ctx.bind_param_lifetime("y", "'b");
        ctx.add_outlives("'b", "'a", "explicit where/generic bound 'b: 'a");
        ctx.set_return_lifetime("'a");
        assert!(ctx.verify_return_place(&Place::from_var("ret"), &[Place::from_var("y")]).is_ok());
    }

    #[test]
    fn lifetime_return_shorter_param_rejected() {
        let mut ctx = LifetimeContext::new();
        ctx.bind_param_lifetime("x", "'a");
        ctx.bind_param_lifetime("y", "'b");
        ctx.set_return_lifetime("'a");
        let err = ctx.verify_return_place(&Place::from_var("ret"), &[Place::from_var("y")]).unwrap_err();
        assert!(err.contains("does not outlive return lifetime `'a`"));
    }

    #[test]
    fn lifetime_return_local_dangling_rejected() {
        let mut ctx = LifetimeContext::new();
        ctx.register_local("local_val");
        ctx.set_return_lifetime("'a");
        let err = ctx
            .verify_return_place(&Place::from_var("ret"), &[Place::from_var("local_val")])
            .unwrap_err();
        assert!(err.contains("referencing local variable `local_val`"));
    }

    #[test]
    fn lifetime_struct_missing_specifier_rejected() {
        let err = LifetimeContext::validate_struct_lifetimes(
            "SliceView",
            &[],
            &[("head".to_string(), None)],
        )
        .unwrap_err();
        assert!(err.contains("without a lifetime specifier"));
    }

    #[test]
    fn lifetime_struct_declared_and_static_ok() {
        assert!(LifetimeContext::validate_struct_lifetimes(
            "SliceView",
            &["'a".to_string()],
            &[
                ("head".to_string(), Some("'a".to_string())),
                ("tag".to_string(), Some("'static".to_string())),
            ],
        )
        .is_ok());
    }
}
// === 10/10 Upgrade: Pin Move Guard & Aliasing/Lifetime Policy ===
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedPlace {
    pub place_path: String,
    pub is_pinned: bool,
    pub is_moved: bool,
}

pub fn verify_pin_move_guards(places: &[PinnedPlace]) -> Result<(), Vec<String>> {
    let mut errs = Vec::new();
    for p in places {
        if p.is_pinned && p.is_moved {
            errs.push(format!(
                "E0710: cannot move out of pinned value '{}'",
                p.place_path
            ));
        }
    }
    if errs.is_empty() { Ok(()) } else { Err(errs) }
}

#[cfg(test)]
mod tests_10of10_pin {
    use super::*;

    #[test]
    fn pin_move_guard_blocks_moving_pinned_value() {
        let cases = vec![PinnedPlace {
            place_path: "self_ref_future".into(),
            is_pinned: true,
            is_moved: true,
        }];
        assert!(verify_pin_move_guards(&cases).is_err());
    }
}

#[cfg(test)]
mod cfg_pin_guard_tests {
    use super::*;

    #[test]
    fn check_borrows_with_pins_blocks_root_and_field_moves() {
        let mut cfg = ControlFlowGraph::new();
        let bb0 = cfg.add_block(
            vec![Statement::Move(Place::from_path("holder.field"))],
            Terminator::Return,
        );
        let _ = bb0;

        let pinned_root = vec![Place::from_var("holder")];
        let err = cfg.check_borrows_with_pins(&pinned_root).unwrap_err();
        assert!(err.contains("E0710"), "expected E0710, got: {err}");

        let mut cfg_ok = ControlFlowGraph::new();
        let _ = cfg_ok.add_block(
            vec![Statement::Move(Place::from_var("other"))],
            Terminator::Return,
        );
        assert!(cfg_ok.check_borrows_with_pins(&pinned_root).is_ok());
    }
}