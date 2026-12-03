//! Decision plumbing shared by the merge engines.
//!
//! Every application site in `ni::merge` and `ni::artifact_merge` builds a
//! [`ProposedChange`] and asks a [`DecisionJournal`], which applies the
//! decider's verdict and records the outcome. The journal is the single
//! source of "what changes exist": approve-all runs it with an all-approved
//! decider and drops the entries, the preview run collects them, and the
//! manual run resolves them through `MergeReview` (Stage 4B Task 3).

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
