//! The catalog of the event types the modules push.

use std::collections::HashSet;
use std::sync::Arc;

use oxb_mod_realtime_port::{Event, Source};

/// Every event type of the sources, sorted by component name; a type declared twice keeps the
/// first declaration.
pub fn catalog(sources: &[Arc<dyn Source>]) -> Vec<Event> {
    let mut seen = HashSet::new();
    let mut out: Vec<Event> = sources
        .iter()
        .flat_map(|s| s.realtime_events())
        .filter(|e| seen.insert(e.kind))
        .collect();
    out.sort_by_key(|e| e.name);
    out
}
