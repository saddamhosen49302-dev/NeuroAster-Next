use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Debug, Clone, Copy)]
pub struct TargetMemoryBudget {
    pub max_stack_bytes: usize,
    pub call_return_bytes: usize,
    pub register_save_bytes: usize,
    pub forbid_recursion: bool,
}

impl TargetMemoryBudget {
    pub const fn intel_8085() -> Self {
        Self {
            max_stack_bytes: 128,
            call_return_bytes: 2,
            register_save_bytes: 2,
            forbid_recursion: true,
        }
    }

    pub const fn embedded_mcu(max_stack_bytes: usize) -> Self {
        Self {
            max_stack_bytes,
            call_return_bytes: 4,
            register_save_bytes: 4,
            forbid_recursion: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafetyDiagnostic {
    pub code: &'static str,
    pub function: String,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct FunctionFrameSummary {
    pub name: String,
    pub local_bytes: usize,
    pub saved_reg_pairs: usize,
    pub callees: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntRange {
    pub min: i64,
    pub max: i64,
}

impl IntRange {
    pub const fn exact(v: i64) -> Self {
        Self { min: v, max: v }
    }

    pub const fn range(min: i64, max: i64) -> Self {
        Self { min, max }
    }
}

#[derive(Debug, Clone)]
pub struct ArrayAccessCheck {
    pub function: String,
    pub array_name: String,
    pub array_len: usize,
    pub index_range: IntRange,
}

pub struct StaticSafetyAnalyzer {
    pub budget: TargetMemoryBudget,
    frames: BTreeMap<String, FunctionFrameSummary>,
    array_accesses: Vec<ArrayAccessCheck>,
}

impl StaticSafetyAnalyzer {
    pub fn new(budget: TargetMemoryBudget) -> Self {
        Self {
            budget,
            frames: BTreeMap::new(),
            array_accesses: Vec::new(),
        }
    }

    pub fn register_function(&mut self, summary: FunctionFrameSummary) {
        self.frames.insert(summary.name.clone(), summary);
    }

    pub fn register_array_access(&mut self, check: ArrayAccessCheck) {
        self.array_accesses.push(check);
    }

    pub fn verify_all(&self, entry_fn: &str) -> Result<usize, Vec<SafetyDiagnostic>> {
        let mut errors = Vec::new();

        for access in &self.array_accesses {
            if access.index_range.min < 0 {
                errors.push(SafetyDiagnostic {
                    code: "E0901",
                    function: access.function.clone(),
                    message: format!(
                        "Negative array index lower bound ({}) on '{}' (len {})",
                        access.index_range.min, access.array_name, access.array_len
                    ),
                });
            }
            if access.index_range.max >= access.array_len as i64 {
                errors.push(SafetyDiagnostic {
                    code: "E0902",
                    function: access.function.clone(),
                    message: format!(
                        "Array out-of-bounds on '{}': index max {} exceeds valid range 0..{}",
                        access.array_name,
                        access.index_range.max,
                        access.array_len.saturating_sub(1)
                    ),
                });
            }
        }

        let mut memo: HashMap<String, usize> = HashMap::new();
        let mut visiting: BTreeSet<String> = BTreeSet::new();

        let worst_stack = self.compute_stack_depth(entry_fn, &mut visiting, &mut memo, &mut errors);

        if worst_stack > self.budget.max_stack_bytes {
            errors.push(SafetyDiagnostic {
                code: "E0903",
                function: entry_fn.to_string(),
                message: format!(
                    "Compile-time stack overflow risk: worst-case call depth from '{}' requires {} bytes, exceeding target budget of {} bytes",
                    entry_fn, worst_stack, self.budget.max_stack_bytes
                ),
            });
        }

        if errors.is_empty() {
            Ok(worst_stack)
        } else {
            Err(errors)
        }
    }

    fn compute_stack_depth(
        &self,
        fn_name: &str,
        visiting: &mut BTreeSet<String>,
        memo: &mut HashMap<String, usize>,
        errors: &mut Vec<SafetyDiagnostic>,
    ) -> usize {
        if let Some(&cached) = memo.get(fn_name) {
            return cached;
        }

        if !visiting.insert(fn_name.to_string()) {
            if self.budget.forbid_recursion {
                errors.push(SafetyDiagnostic {
                    code: "E0904",
                    function: fn_name.to_string(),
                    message: format!(
                        "Unbounded recursion detected involving '{}': forbidden on 8085/embedded targets due to finite hardware stack",
                        fn_name
                    ),
                });
            }
            return 0;
        }

        let Some(frame) = self.frames.get(fn_name) else {
            visiting.remove(fn_name);
            let ext_cost = self.budget.call_return_bytes + (2 * self.budget.register_save_bytes);
            memo.insert(fn_name.to_string(), ext_cost);
            return ext_cost;
        };

        let self_bytes = self.budget.call_return_bytes
            + frame.local_bytes
            + (frame.saved_reg_pairs * self.budget.register_save_bytes);

        let mut max_child_bytes = 0;
        for callee in &frame.callees {
            let child_cost = self.compute_stack_depth(callee, visiting, memo, errors);
            if child_cost > max_child_bytes {
                max_child_bytes = child_cost;
            }
        }

        visiting.remove(fn_name);
        let total = self_bytes + max_child_bytes;
        memo.insert(fn_name.to_string(), total);
        total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catches_8085_recursion_and_oob() {
        let mut analyzer = StaticSafetyAnalyzer::new(TargetMemoryBudget::intel_8085());
        let main_fn = FunctionFrameSummary {
            name: "main".into(),
            local_bytes: 8,
            saved_reg_pairs: 2,
            callees: BTreeSet::from(["sensor_loop".into()]),
        };
        let loop_fn = FunctionFrameSummary {
            name: "sensor_loop".into(),
            local_bytes: 4,
            saved_reg_pairs: 1,
            callees: BTreeSet::from(["sensor_loop".into()]),
        };
        analyzer.register_function(main_fn);
        analyzer.register_function(loop_fn);
        analyzer.register_array_access(ArrayAccessCheck {
            function: "main".into(),
            array_name: "adc_samples".into(),
            array_len: 8,
            index_range: IntRange::range(0, 8),
        });

        let errs = analyzer.verify_all("main").unwrap_err();
        assert!(errs.iter().any(|e| e.code == "E0902"));
        assert!(errs.iter().any(|e| e.code == "E0904"));
    }
}

