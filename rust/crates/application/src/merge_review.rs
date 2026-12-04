//! Decision plumbing shared by the merge engines.
//!
//! Every application site in `ni::merge` and `ni::artifact_merge` builds a
//! [`ProposedChange`] and asks a [`DecisionJournal`], which applies the
//! decider's verdict and records the outcome. The journal is the single
//! source of "what changes exist": approve-all runs it with an all-approved
//! decider and drops the entries, the preview run collects them, and the
//! manual run resolves them through [`MergeReview`].

use catalog_domain::{AttributeDecision, DecisionRecord, EntityDecision, ResolvedChange};
use std::collections::{BTreeMap, BTreeSet};

/// Where a proposed change comes from. The four merge sources plus the two
/// price books, which are separate inputs and separate tree rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MergeSource {
    Master,
    Sales,
    PricebookList,
    PricebookSale,
    Inventory,
}

impl MergeSource {
    /// The stable string shown in the review UI and stored in the record.
    pub fn as_str(self) -> &'static str {
        match self {
            MergeSource::Master => "master",
            MergeSource::Sales => "sales",
            MergeSource::PricebookList => "list-price",
            MergeSource::PricebookSale => "sale-price",
            MergeSource::Inventory => "inventory",
        }
    }
}

/// The catalog entity a change belongs to. Products and categories are
/// separate namespaces, so the key carries the kind.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum EntityId {
    Product(String),
    Category(String),
}

impl EntityId {
    /// The decision key: `product:<id>` or `category:<id>`.
    pub fn key(&self) -> String {
        match self {
            EntityId::Product(id) => format!("product:{id}"),
            EntityId::Category(id) => format!("category:{id}"),
        }
    }
}

/// The verdict for one proposed change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Approved,
    Rejected,
}

impl Decision {
    /// Parses the UI's action strings; anything else is not a decision.
    pub fn parse(value: &str) -> Option<Decision> {
        match value {
            "approved" => Some(Decision::Approved),
            "rejected" => Some(Decision::Rejected),
            _ => None,
        }
    }
}

/// One proposed change with the values on both sides of the decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposedChange {
    pub source: MergeSource,
    pub entity: EntityId,
    /// Unique within the entity: `images`, `page-attributes`,
    /// `classification-category`, `custom-attribute:<id>`, `display-names`,
    /// `category`, `category-assignment:<cid>`, `prices`, `stock`.
    pub attribute: String,
    /// `"added"` when the target is absent before the merge, else `"updated"`.
    pub kind: &'static str,
    /// The value kept when the change is rejected.
    pub old: String,
    /// The value kept when the change is approved.
    pub proposed: String,
}

/// A change with the decision the journal recorded for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoggedChange {
    pub change: ProposedChange,
    pub decision: Decision,
}

/// Asks the decider for every proposed change and records the outcomes.
///
/// An `updated` change whose `old == proposed` is a no-op: it is
/// auto-approved and **not** logged, because rejecting it could not change
/// any value (the replacement still happens, so approve-all output ordering
/// stays reference-identical). An `added` change is always real, even when
/// its value is blank, because a missing element differs from an empty one.
pub struct DecisionJournal<'a> {
    decide: &'a mut dyn FnMut(&ProposedChange) -> Decision,
    entries: Vec<LoggedChange>,
}

impl<'a> DecisionJournal<'a> {
    pub fn new(decide: &'a mut dyn FnMut(&ProposedChange) -> Decision) -> Self {
        Self {
            decide,
            entries: Vec::new(),
        }
    }

    /// Applies the decider's verdict and records the change with it.
    pub fn ask(&mut self, change: ProposedChange) -> Decision {
        if change.kind == "updated" && change.old == change.proposed {
            return Decision::Approved;
        }
        let decision = (self.decide)(&change);
        self.entries.push(LoggedChange { change, decision });
        decision
    }

    /// Every asked change in application order, with its decision.
    pub fn into_entries(self) -> Vec<LoggedChange> {
        self.entries
    }
}

/// The decision a change resolved to, as the review reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectiveState {
    Pending,
    Approved,
    Rejected,
}

impl From<Decision> for EffectiveState {
    fn from(decision: Decision) -> Self {
        match decision {
            Decision::Approved => EffectiveState::Approved,
            Decision::Rejected => EffectiveState::Rejected,
        }
    }
}

/// Pending/approved/rejected counts over every change, unfiltered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReviewCounts {
    pub pending: usize,
    pub approved: usize,
    pub rejected: usize,
}

/// The review's row filter, as the UI sends it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewFilter {
    All,
    Pending,
    Approved,
    Rejected,
}

impl ReviewFilter {
    /// Parses the UI's filter strings; anything unknown shows everything.
    pub fn parse(value: &str) -> Self {
        match value {
            "pending" => ReviewFilter::Pending,
            "approved" => ReviewFilter::Approved,
            "rejected" => ReviewFilter::Rejected,
            _ => ReviewFilter::All,
        }
    }

    fn matches(self, state: EffectiveState) -> bool {
        match self {
            ReviewFilter::All => true,
            ReviewFilter::Pending => state == EffectiveState::Pending,
            ReviewFilter::Approved => state == EffectiveState::Approved,
            ReviewFilter::Rejected => state == EffectiveState::Rejected,
        }
    }
}

/// One row of the review tree: an entity header or one of its changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewRow {
    /// `"entity"` or `"attribute"`.
    pub kind: &'static str,
    /// The bare display id (`P1`, `telefonos`).
    pub entity: String,
    /// `product:<id>` or `category:<id>` — the decision key.
    pub entity_key: String,
    /// Empty on entity rows.
    pub attribute: String,
    /// `MergeSource::as_str()`; empty on entity rows.
    pub source: String,
    /// `"added"` / `"updated"`; empty on entity rows.
    pub change_kind: String,
    pub old: String,
    pub proposed: String,
    /// `pending` / `approved` / `rejected`; entity rows may also be `mixed`.
    pub decision: String,
    /// True on attribute rows carrying an explicit decision.
    pub is_override: bool,
}

/// The three-level decision state over one preview's changes.
///
/// Resolution order: explicit attribute override > explicit entity decision >
/// global default > pending. The maps are `BTreeMap`s, so `record()` lists
/// selections in key order and row grouping never depends on hash order.
pub struct MergeReview {
    changes: Vec<ProposedChange>,
    /// The previewed `(entity key, attribute)` pairs: membership is what
    /// separates "a change the user reviewed" from anything else, so an
    /// input that changed after the preview can never inherit a decision.
    keys: BTreeSet<(String, String)>,
    global: Option<Decision>,
    entities: BTreeMap<String, Decision>,
    overrides: BTreeMap<String, BTreeMap<String, Decision>>,
}

impl MergeReview {
    /// A review over the preview's changes: everything starts pending.
    pub fn new(changes: Vec<ProposedChange>) -> Self {
        let keys = changes
            .iter()
            .map(|change| (change.entity.key(), change.attribute.clone()))
            .collect();
        Self {
            changes,
            keys,
            global: None,
            entities: BTreeMap::new(),
            overrides: BTreeMap::new(),
        }
    }

    /// The default for every change nobody resolved.
    pub fn set_global(&mut self, decision: Decision) {
        self.global = Some(decision);
    }

    /// An entity-level decision: it applies to all of the entity's changes
    /// that carry no explicit override.
    pub fn set_entity(&mut self, entity_key: &str, decision: Decision) {
        self.entities.insert(entity_key.to_string(), decision);
    }

    /// An explicit attribute override: it beats the entity decision.
    pub fn set_attribute(&mut self, entity_key: &str, attribute: &str, decision: Decision) {
        self.overrides
            .entry(entity_key.to_string())
            .or_default()
            .insert(attribute.to_string(), decision);
    }

    /// The cascade: attribute override > entity decision > global > pending.
    /// A change the preview never saw is not part of the review, so it stays
    /// pending — the cascade only ever resolves the changes the user saw.
    pub fn effective(&self, change: &ProposedChange) -> EffectiveState {
        let entity_key = change.entity.key();
        if !self
            .keys
            .contains(&(entity_key.clone(), change.attribute.clone()))
        {
            return EffectiveState::Pending;
        }
        if let Some(decision) = self
            .overrides
            .get(&entity_key)
            .and_then(|attributes| attributes.get(&change.attribute))
        {
            return (*decision).into();
        }
        if let Some(decision) = self.entities.get(&entity_key) {
            return (*decision).into();
        }
        self.global.map_or(EffectiveState::Pending, Into::into)
    }

    /// Pending/approved/rejected over every change, unfiltered.
    pub fn counts(&self) -> ReviewCounts {
        let mut counts = ReviewCounts::default();
        for change in &self.changes {
            match self.effective(change) {
                EffectiveState::Pending => counts.pending += 1,
                EffectiveState::Approved => counts.approved += 1,
                EffectiveState::Rejected => counts.rejected += 1,
            }
        }
        counts
    }

    /// False while any change still resolves to pending (exit-gate line 5:
    /// `merge_manual` refuses to write in that state).
    pub fn is_complete(&self) -> bool {
        self.changes
            .iter()
            .all(|change| self.effective(change) != EffectiveState::Pending)
    }

    /// The decider `merge_manual` feeds to the engines: everything not
    /// explicitly approved resolves to `Rejected`, so an unresolved or
    /// unknown change is never applied.
    pub fn decider(&self) -> impl FnMut(&ProposedChange) -> Decision + '_ {
        move |change| match self.effective(change) {
            EffectiveState::Approved => Decision::Approved,
            _ => Decision::Rejected,
        }
    }

    /// The selections and every resolution for `merge-decision.json`.
    pub fn record(&self) -> DecisionRecord {
        DecisionRecord {
            mode: "manual".to_string(),
            global: self.global.map_or("pending", decision_str).to_string(),
            entities: self
                .entities
                .iter()
                .map(|(entity, decision)| EntityDecision {
                    entity: entity.clone(),
                    action: decision_str(*decision).to_string(),
                })
                .collect(),
            overrides: self
                .overrides
                .iter()
                .flat_map(|(entity, attributes)| {
                    attributes
                        .iter()
                        .map(move |(attribute, decision)| AttributeDecision {
                            entity: entity.clone(),
                            attribute: attribute.clone(),
                            action: decision_str(*decision).to_string(),
                        })
                })
                .collect(),
            resolved: self
                .changes
                .iter()
                .map(|change| ResolvedChange {
                    entity: change.entity.key(),
                    attribute: change.attribute.clone(),
                    decision: state_str(self.effective(change)).to_string(),
                })
                .collect(),
        }
    }

    /// The review tree: products first and categories after, each entity in
    /// first-appearance order followed by its attribute rows in preview
    /// order. A filter keeps the matching attribute rows and keeps an entity
    /// row only when at least one child survives.
    pub fn rows(&self, filter: ReviewFilter) -> Vec<ReviewRow> {
        let mut products: Vec<(String, String)> = Vec::new();
        let mut categories: Vec<(String, String)> = Vec::new();
        for change in &self.changes {
            let key = change.entity.key();
            let (list, display) = match &change.entity {
                EntityId::Product(id) => (&mut products, id),
                EntityId::Category(id) => (&mut categories, id),
            };
            if !list.iter().any(|(existing, _)| *existing == key) {
                list.push((key, display.clone()));
            }
        }

        let mut rows = Vec::new();
        for entities in [&products, &categories] {
            for (key, display) in entities {
                let visible: Vec<&ProposedChange> = self
                    .changes
                    .iter()
                    .filter(|change| change.entity.key() == *key)
                    .filter(|change| filter.matches(self.effective(change)))
                    .collect();
                if visible.is_empty() {
                    continue;
                }
                rows.push(ReviewRow {
                    kind: "entity",
                    entity: display.clone(),
                    entity_key: key.clone(),
                    attribute: String::new(),
                    source: String::new(),
                    change_kind: String::new(),
                    old: String::new(),
                    proposed: String::new(),
                    decision: self.entity_badge(key),
                    is_override: false,
                });
                for change in visible {
                    rows.push(ReviewRow {
                        kind: "attribute",
                        entity: display.clone(),
                        entity_key: key.clone(),
                        attribute: change.attribute.clone(),
                        source: change.source.as_str().to_string(),
                        change_kind: change.kind.to_string(),
                        old: change.old.clone(),
                        proposed: change.proposed.clone(),
                        decision: state_str(self.effective(change)).to_string(),
                        is_override: self
                            .overrides
                            .get(key)
                            .is_some_and(|attributes| attributes.contains_key(&change.attribute)),
                    });
                }
            }
        }
        rows
    }

    /// The entity header's badge: its explicit decision when set, otherwise
    /// the aggregate of its children (`"mixed"` when they disagree).
    fn entity_badge(&self, key: &str) -> String {
        if let Some(decision) = self.entities.get(key) {
            return decision_str(*decision).to_string();
        }
        let mut states = self
            .changes
            .iter()
            .filter(|change| change.entity.key() == key)
            .map(|change| self.effective(change));
        let Some(first) = states.next() else {
            return "pending".to_string();
        };
        if states.all(|state| state == first) {
            state_str(first).to_string()
        } else {
            "mixed".to_string()
        }
    }
}

fn decision_str(decision: Decision) -> &'static str {
    match decision {
        Decision::Approved => "approved",
        Decision::Rejected => "rejected",
    }
}

fn state_str(state: EffectiveState) -> &'static str {
    match state {
        EffectiveState::Pending => "pending",
        EffectiveState::Approved => "approved",
        EffectiveState::Rejected => "rejected",
    }
}
