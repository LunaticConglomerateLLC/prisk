//! Deterministic resource limits. All of them count work, never time.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Largest blob that is read at all.
    pub max_file_bytes: u64,
    /// Total bytes of content that content detectors may inspect per run.
    pub max_total_bytes: u64,
    /// Total syntax-tree nodes that may be visited per run.
    pub max_node_visits: u64,
    /// Facts that may be emitted per run.
    pub max_facts: usize,
    /// Changed paths accepted per run.
    pub max_paths: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_file_bytes: 1024 * 1024,
            max_total_bytes: 128 * 1024 * 1024,
            max_node_visits: 50_000_000,
            max_facts: 100_000,
            max_paths: 100_000,
        }
    }
}

/// What remains of the per-run budgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    bytes_left: u64,
    nodes_left: u64,
}

/// Which budget ran out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exhausted {
    Bytes,
    Nodes,
}

impl Budget {
    pub fn new(limits: &Limits) -> Self {
        Budget {
            bytes_left: limits.max_total_bytes,
            nodes_left: limits.max_node_visits,
        }
    }

    /// Charges `n` bytes. Nothing is charged when the budget cannot cover it.
    pub fn take_bytes(&mut self, n: u64) -> Result<(), Exhausted> {
        if n > self.bytes_left {
            return Err(Exhausted::Bytes);
        }
        self.bytes_left -= n;
        Ok(())
    }

    /// Charges `n` node visits. The budget is spent entirely on failure, so a
    /// later file cannot slip in under what an earlier one left behind.
    pub fn visit(&mut self, n: u64) -> Result<(), Exhausted> {
        if n > self.nodes_left {
            self.nodes_left = 0;
            return Err(Exhausted::Nodes);
        }
        self.nodes_left -= n;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundary_below_at_and_above_the_byte_limit() {
        let limits = Limits {
            max_total_bytes: 10,
            ..Limits::default()
        };
        let mut below = Budget::new(&limits);
        assert_eq!(below.take_bytes(9), Ok(()));
        let mut at = Budget::new(&limits);
        assert_eq!(at.take_bytes(10), Ok(()));
        assert_eq!(at.take_bytes(1), Err(Exhausted::Bytes));
        let mut above = Budget::new(&limits);
        assert_eq!(above.take_bytes(11), Err(Exhausted::Bytes));
        assert_eq!(above.take_bytes(10), Ok(()));
    }

    #[test]
    fn node_budget_is_spent_entirely_on_breach() {
        let limits = Limits {
            max_node_visits: 5,
            ..Limits::default()
        };
        let mut budget = Budget::new(&limits);
        assert_eq!(budget.visit(5), Ok(()));
        assert_eq!(budget.visit(1), Err(Exhausted::Nodes));
        let mut budget = Budget::new(&limits);
        assert_eq!(budget.visit(6), Err(Exhausted::Nodes));
        assert_eq!(budget.visit(1), Err(Exhausted::Nodes));
    }
}
