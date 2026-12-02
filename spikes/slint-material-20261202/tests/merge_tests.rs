use makrozai_catalog_spike_lib::merge::{
    MergeChange, MergeDecision, apply_attribute_action, apply_entity_action, apply_global_action,
    can_finalize, counters,
};

fn change(entity: &str, attribute: &str) -> MergeChange {
    MergeChange {
        entity: entity.to_string(),
        attribute: attribute.to_string(),
        old_value: "old".to_string(),
        new_value: "new".to_string(),
        decision: MergeDecision::Pending,
        overridden: false,
    }
}

#[test]
fn entity_approval_changes_all_child_attributes() {
    let mut changes = vec![
        change("product-1", "price"),
        change("product-1", "brand"),
        change("product-2", "price"),
    ];

    apply_entity_action(&mut changes, "product-1", true);

    assert_eq!(changes[0].decision, MergeDecision::Approved);
    assert_eq!(changes[1].decision, MergeDecision::Approved);
    assert_eq!(changes[2].decision, MergeDecision::Pending);
}

#[test]
fn explicit_attribute_override_survives_later_entity_rejection() {
    let mut changes = vec![change("product-1", "price"), change("product-1", "brand")];

    apply_entity_action(&mut changes, "product-1", true);
    apply_attribute_action(&mut changes[0], false);
    apply_entity_action(&mut changes, "product-1", false);

    assert_eq!(changes[0].decision, MergeDecision::Rejected);
    assert!(changes[0].overridden);
    assert_eq!(changes[1].decision, MergeDecision::Rejected);
    assert!(!changes[1].overridden);
}

#[test]
fn counters_partition_total_and_track_overrides() {
    let mut changes = vec![
        change("product-1", "price"),
        change("product-1", "brand"),
        change("product-2", "price"),
        change("product-2", "brand"),
    ];
    apply_attribute_action(&mut changes[0], true);
    apply_entity_action(&mut changes, "product-2", true);
    apply_attribute_action(&mut changes[2], false);

    let (pending, approved, rejected, overridden) = counters(&changes);

    assert_eq!(pending + approved + rejected, changes.len());
    assert_eq!(pending, 1);
    assert_eq!(approved, 2);
    assert_eq!(rejected, 1);
    assert_eq!(overridden, 2);
}

#[test]
fn finalization_requires_zero_pending_changes() {
    let mut changes = vec![change("product-1", "price")];

    assert!(!can_finalize(&changes));
    apply_attribute_action(&mut changes[0], true);
    assert!(can_finalize(&changes));
}

#[test]
fn global_approval_clears_every_override() {
    let mut changes = vec![
        change("product-1", "price"),
        change("product-1", "brand"),
        change("product-2", "price"),
    ];
    apply_attribute_action(&mut changes[0], false);

    apply_global_action(&mut changes, true);

    assert!(
        changes
            .iter()
            .all(|change| change.decision == MergeDecision::Approved)
    );
    assert!(changes.iter().all(|change| !change.overridden));
    assert!(can_finalize(&changes));
}
