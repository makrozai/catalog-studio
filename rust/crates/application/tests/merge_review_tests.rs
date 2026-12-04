//! Merge review bookkeeping tests (Stage 4B Task 3): the cascade, the
//! counters, the row grouping, the filter, and the decision record.

use catalog_application::merge_review::{
    Decision, EffectiveState, EntityId, MergeReview, MergeSource, ProposedChange, ReviewCounts,
    ReviewFilter,
};

/// One reviewable change between two fixed values.
fn change(entity: EntityId, attribute: &str) -> ProposedChange {
    ProposedChange {
        source: MergeSource::Master,
        entity,
        attribute: attribute.to_string(),
        kind: "updated",
        old: "before".to_string(),
        proposed: "after".to_string(),
    }
}

fn product(id: &str) -> EntityId {
    EntityId::Product(id.to_string())
}

fn category(id: &str) -> EntityId {
    EntityId::Category(id.to_string())
}

#[test]
fn attribute_overrides_beat_entity_decisions_which_beat_the_global_default() {
    let changes = vec![
        change(product("P1"), "images"),
        change(product("P1"), "page-attributes"),
        change(product("P2"), "images"),
    ];
    let mut review = MergeReview::new(changes.clone());

    // Nothing set: every change is pending.
    assert_eq!(
        review.effective(&changes[0]),
        EffectiveState::Pending,
        "no global, no entity, no override"
    );

    // The global default covers what nobody resolved.
    review.set_global(Decision::Approved);
    assert_eq!(review.effective(&changes[0]), EffectiveState::Approved);
    assert_eq!(review.effective(&changes[2]), EffectiveState::Approved);

    // An entity decision beats the global default for its children only.
    review.set_entity(&product("P1").key(), Decision::Rejected);
    assert_eq!(review.effective(&changes[0]), EffectiveState::Rejected);
    assert_eq!(review.effective(&changes[1]), EffectiveState::Rejected);
    assert_eq!(
        review.effective(&changes[2]),
        EffectiveState::Approved,
        "another entity is untouched"
    );

    // An explicit attribute override beats the entity decision.
    review.set_attribute(&product("P1").key(), "images", Decision::Approved);
    assert_eq!(review.effective(&changes[0]), EffectiveState::Approved);
    assert_eq!(review.effective(&changes[1]), EffectiveState::Rejected);
}

#[test]
fn an_unresolved_change_keeps_the_review_incomplete_and_the_counters_honest() {
    let changes = vec![
        change(product("P1"), "images"),
        change(product("P2"), "images"),
    ];
    let mut review = MergeReview::new(changes);

    assert!(!review.is_complete());
    assert_eq!(
        review.counts(),
        ReviewCounts {
            pending: 2,
            approved: 0,
            rejected: 0
        }
    );

    review.set_global(Decision::Approved);
    assert!(review.is_complete());
    assert_eq!(
        review.counts(),
        ReviewCounts {
            pending: 0,
            approved: 2,
            rejected: 0
        }
    );

    // An explicit rejection moves exactly one counter and stays complete.
    review.set_attribute(&product("P2").key(), "images", Decision::Rejected);
    assert!(review.is_complete());
    assert_eq!(
        review.counts(),
        ReviewCounts {
            pending: 0,
            approved: 1,
            rejected: 1
        }
    );
}

#[test]
fn every_change_key_is_unique_and_rows_group_by_first_appearance() {
    let changes = vec![
        change(product("P1"), "images"),
        change(category("C1"), "display-names"),
        change(product("P1"), "prices"),
        change(product("P2"), "images"),
        change(category("C1"), "page-attributes"),
    ];
    // The decision contract: (entity key, attribute) identifies one change.
    let mut keys: Vec<String> = changes
        .iter()
        .map(|c| format!("{}|{}", c.entity.key(), c.attribute))
        .collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), changes.len());

    let review = MergeReview::new(changes);
    let rows = review.rows(ReviewFilter::All);

    // 5 attribute rows + 3 entity rows: nothing lost, nothing duplicated.
    assert_eq!(rows.len(), 8);

    // Products first, then categories, each in first-appearance order.
    let entities: Vec<&str> = rows
        .iter()
        .filter(|row| row.kind == "entity")
        .map(|row| row.entity.as_str())
        .collect();
    assert_eq!(entities, ["P1", "P2", "C1"]);

    // Each entity's attribute rows follow it contiguously, in preview order.
    let attributes: Vec<(&str, &str)> = rows
        .iter()
        .filter(|row| row.kind == "attribute")
        .map(|row| (row.entity.as_str(), row.attribute.as_str()))
        .collect();
    assert_eq!(
        attributes,
        [
            ("P1", "images"),
            ("P1", "prices"),
            ("P2", "images"),
            ("C1", "display-names"),
            ("C1", "page-attributes"),
        ]
    );
}

#[test]
fn entity_rows_aggregate_their_children_and_mark_mixed_states() {
    let changes = vec![
        change(product("P1"), "images"),
        change(product("P1"), "prices"),
    ];
    let mut review = MergeReview::new(changes);

    // All pending -> the badge says pending.
    assert_eq!(review.rows(ReviewFilter::All)[0].decision, "pending");
    // One approved, one pending -> mixed.
    review.set_attribute(&product("P1").key(), "images", Decision::Approved);
    assert_eq!(review.rows(ReviewFilter::All)[0].decision, "mixed");
    // Both approved -> approved.
    review.set_attribute(&product("P1").key(), "prices", Decision::Approved);
    assert_eq!(review.rows(ReviewFilter::All)[0].decision, "approved");

    // An explicit entity decision wins the badge...
    review.set_entity(&product("P1").key(), Decision::Rejected);
    let rows = review.rows(ReviewFilter::All);
    assert_eq!(rows[0].decision, "rejected");
    // ...while the children keep their own effective decisions, and only
    // explicitly decided attribute rows carry the override indicator.
    assert!(!rows[0].is_override);
    assert_eq!(rows[1].decision, "approved");
    assert!(rows[1].is_override);
    assert_eq!(rows[2].decision, "approved");
    assert!(rows[2].is_override);
}

#[test]
fn the_record_lists_explicit_selections_and_every_resolution_in_order() {
    let changes = vec![
        change(product("P1"), "images"),
        change(product("P1"), "prices"),
        change(category("C1"), "display-names"),
    ];
    let mut review = MergeReview::new(changes);
    review.set_global(Decision::Approved);
    review.set_entity(&product("P1").key(), Decision::Approved);
    review.set_entity(&category("C1").key(), Decision::Rejected);
    review.set_attribute(&product("P1").key(), "prices", Decision::Rejected);

    let record = review.record();
    assert_eq!(record.mode, "manual");
    assert_eq!(record.global, "approved");

    // Explicit selections only, in entity-key order.
    assert_eq!(
        record
            .entities
            .iter()
            .map(|entry| (entry.entity.as_str(), entry.action.as_str()))
            .collect::<Vec<_>>(),
        [("category:C1", "rejected"), ("product:P1", "approved")]
    );
    assert_eq!(
        record
            .overrides
            .iter()
            .map(|entry| (
                entry.entity.as_str(),
                entry.attribute.as_str(),
                entry.action.as_str()
            ))
            .collect::<Vec<_>>(),
        [("product:P1", "prices", "rejected")]
    );

    // Every change resolved, in preview order.
    assert_eq!(
        record
            .resolved
            .iter()
            .map(|entry| (
                entry.entity.as_str(),
                entry.attribute.as_str(),
                entry.decision.as_str()
            ))
            .collect::<Vec<_>>(),
        [
            ("product:P1", "images", "approved"),
            ("product:P1", "prices", "rejected"),
            ("category:C1", "display-names", "rejected"),
        ]
    );
}

#[test]
fn filter_narrows_attribute_rows_and_keeps_entities_with_visible_children() {
    let changes = vec![
        change(product("P1"), "images"),
        change(product("P1"), "prices"),
        change(product("P2"), "images"),
    ];
    let mut review = MergeReview::new(changes);
    review.set_attribute(&product("P1").key(), "images", Decision::Approved);

    // All: two entity rows + three attribute rows.
    assert_eq!(review.rows(ReviewFilter::All).len(), 5);

    // Approved: P1's images plus P1's entity row (it has a visible child);
    // P2 has nothing approved, so its entity row disappears.
    let approved = review.rows(ReviewFilter::Approved);
    assert_eq!(approved.len(), 2);
    assert_eq!(approved[0].kind, "entity");
    assert_eq!(approved[0].entity, "P1");
    assert_eq!(approved[1].attribute, "images");

    // Pending: the two unresolved attributes, each under its entity row.
    assert_eq!(review.rows(ReviewFilter::Pending).len(), 4);

    // Rejected: nothing, so no rows at all.
    assert_eq!(review.rows(ReviewFilter::Rejected).len(), 0);
}

#[test]
fn filter_parse_accepts_the_ui_strings_and_defaults_to_all() {
    assert_eq!(ReviewFilter::parse("all"), ReviewFilter::All);
    assert_eq!(ReviewFilter::parse("pending"), ReviewFilter::Pending);
    assert_eq!(ReviewFilter::parse("approved"), ReviewFilter::Approved);
    assert_eq!(ReviewFilter::parse("rejected"), ReviewFilter::Rejected);
    assert_eq!(ReviewFilter::parse("anything-else"), ReviewFilter::All);
}

#[test]
fn an_unknown_change_resolves_to_pending_even_with_a_global_decision() {
    let changes = vec![change(product("P1"), "images")];
    let mut review = MergeReview::new(changes);
    review.set_global(Decision::Approved);

    // A change the preview never saw (the inputs changed on disk between
    // preview and apply) must not inherit the global default: it stays
    // pending, so the decider's fail-safe rejects it (exit-gate line 5).
    let stranger = change(product("P9"), "images");
    assert_eq!(review.effective(&stranger), EffectiveState::Pending);
    let mut decider = review.decider();
    assert_eq!(decider(&stranger), Decision::Rejected);

    // The previewed change still resolves through the cascade.
    let known = change(product("P1"), "images");
    assert_eq!(review.effective(&known), EffectiveState::Approved);
    assert_eq!(decider(&known), Decision::Approved);
}

#[test]
fn decision_parse_accepts_only_the_two_action_strings() {
    assert_eq!(Decision::parse("approved"), Some(Decision::Approved));
    assert_eq!(Decision::parse("rejected"), Some(Decision::Rejected));
    assert_eq!(Decision::parse("pending"), None);
    assert_eq!(Decision::parse(""), None);
}
