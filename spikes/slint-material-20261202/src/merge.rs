#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeDecision {
    Pending,
    Approved,
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeChange {
    pub entity: String,
    pub attribute: String,
    pub old_value: String,
    pub new_value: String,
    pub decision: MergeDecision,
    pub overridden: bool,
}

pub fn apply_entity_action(changes: &mut [MergeChange], entity: &str, approve: bool) {
    let decision = if approve {
        MergeDecision::Approved
    } else {
        MergeDecision::Rejected
    };

    for change in changes.iter_mut().filter(|change| change.entity == entity) {
        if !change.overridden {
            change.decision = decision;
        }
    }
}

pub fn apply_attribute_action(change: &mut MergeChange, approve: bool) {
    change.decision = if approve {
        MergeDecision::Approved
    } else {
        MergeDecision::Rejected
    };
    change.overridden = true;
}

pub fn apply_global_action(changes: &mut [MergeChange], approve: bool) {
    let decision = if approve {
        MergeDecision::Approved
    } else {
        MergeDecision::Rejected
    };

    for change in changes.iter_mut() {
        change.decision = decision;
        change.overridden = false;
    }
}

pub fn counters(changes: &[MergeChange]) -> (usize, usize, usize, usize) {
    let mut pending = 0;
    let mut approved = 0;
    let mut rejected = 0;
    let mut overridden = 0;

    for change in changes {
        match change.decision {
            MergeDecision::Pending => pending += 1,
            MergeDecision::Approved => approved += 1,
            MergeDecision::Rejected => rejected += 1,
        }
        if change.overridden {
            overridden += 1;
        }
    }

    (pending, approved, rejected, overridden)
}

pub fn can_finalize(changes: &[MergeChange]) -> bool {
    counters(changes).0 == 0
}
