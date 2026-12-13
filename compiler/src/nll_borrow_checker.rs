use std::collections::HashSet;

pub type BlockId = usize;
pub type VarId = String;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BorrowKind {
    Shared,  // &x
    Mutable, // &mut x
}

#[derive(Debug, Clone)]
pub enum Statement {
    Assign(VarId),
    Borrow {
        target: VarId,
        source: VarId,
        kind: BorrowKind,
    },
    Use(VarId),
    Mutate(VarId),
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
    pub borrower: VarId,
    pub owner: VarId,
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

    pub fn compute_liveness(&self) -> (Vec<HashSet<VarId>>, Vec<HashSet<VarId>>) {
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
                        new_out.extend(live_in[*target].clone());
                    }
                    Terminator::Branch { cond, true_bb, false_bb } => {
                        new_out.extend(live_in[*true_bb].clone());
                        new_out.extend(live_in[*false_bb].clone());
                        new_out.insert(cond.clone());
                    }
                    Terminator::Return => {}
                }

                let mut current_live = new_out.clone();
                for stmt in bb.statements.iter().rev() {
                    match stmt {
                        Statement::Assign(var) => {
                            current_live.remove(var);
                        }
                        Statement::Borrow { target, source, .. } => {
                            current_live.remove(target);
                            current_live.insert(source.clone());
                        }
                        Statement::Use(var) | Statement::Mutate(var) => {
                            current_live.insert(var.clone());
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

    pub fn check_borrows(&self) -> Result<(), String> {
        let (_, live_out) = self.compute_liveness();

        for bb in &self.blocks {
            let mut live_after_stmt = vec![HashSet::new(); bb.statements.len()];
            let mut running_live = live_out[bb.id].clone();

            for (idx, stmt) in bb.statements.iter().enumerate().rev() {
                live_after_stmt[idx] = running_live.clone();
                match stmt {
                    Statement::Assign(v) => { running_live.remove(v); }
                    Statement::Borrow { target, source, .. } => {
                        running_live.remove(target);
                        running_live.insert(source.clone());
                    }
                    Statement::Use(v) | Statement::Mutate(v) => {
                        running_live.insert(v.clone());
                    }
                }
            }

            let mut active_loans: Vec<ActiveLoan> = Vec::new();

            for (idx, stmt) in bb.statements.iter().enumerate() {
                let live_now = &live_after_stmt[idx];
                active_loans.retain(|loan| live_now.contains(&loan.borrower));

                match stmt {
                    Statement::Borrow { target, source, kind } => {
                        for loan in &active_loans {
                            if loan.owner == *source {
                                if *kind == BorrowKind::Mutable || loan.kind == BorrowKind::Mutable {
                                    return Err(format!(
                                        "[Borrow Error] Block #{}: '{}' is already borrowed by '{}' as {:?}",
                                        bb.id, source, loan.borrower, loan.kind
                                    ));
                                }
                            }
                        }
                        active_loans.push(ActiveLoan {
                            borrower: target.clone(),
                            owner: source.clone(),
                            kind: kind.clone(),
                        });
                    }
                    Statement::Mutate(var) => {
                        if let Some(loan) = active_loans.iter().find(|l| l.owner == *var) {
                            return Err(format!(
                                "[Mutation Error] Block #{}: cannot mutate '{}' while '{}' is active",
                                bb.id, var, loan.borrower
                            ));
                        }
                    }
                    Statement::Use(var) => {
                        if let Some(loan) = active_loans.iter().find(|l| l.owner == *var && l.kind == BorrowKind::Mutable) {
                            return Err(format!(
                                "[Read Error] Block #{}: cannot read '{}' while mutable borrow '{}' is active",
                                bb.id, var, loan.borrower
                            ));
                        }
                    }
                    Statement::Assign(_) => {}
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
                Statement::Mutate("x".into()), // r এখনো ভবিষ্যতে ব্যবহৃত হবে, তাই এরর দেবে
                Statement::Use("r".into()),
            ],
            Terminator::Return,
        );
        assert!(cfg.check_borrows().is_err());
    }
}
