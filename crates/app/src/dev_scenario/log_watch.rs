//! Keeps count of the warnings and errors the app logs, so a scenario can
//! assert "no error lines" and quote the ones there were — without anyone
//! reading `jellyrs.log` back from disk. A `tracing` layer: every warning
//! and error passes through [`Watch::on_event`] on whichever thread logged
//! it, which takes a lock only long enough to bump a counter.

use std::fmt::Write as _;
use std::sync::{Mutex, PoisonError};

use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;

/// Distinct messages kept; a run that produces more than this many kinds
/// of warning has bigger problems than a truncated list.
const MAX_KINDS: usize = 200;

/// One kind of line: every occurrence of the same message from the same
/// place, with the first one's details kept as the example.
#[derive(Debug, Clone)]
pub(super) struct Kind {
    pub(super) is_error: bool,
    pub(super) target: String,
    pub(super) message: String,
    /// The first occurrence's other fields, as `key=value` pairs.
    pub(super) first_fields: String,
    pub(super) count: u32,
}

static SEEN: Mutex<Vec<Kind>> = Mutex::new(Vec::new());

/// The layer to add to the subscriber.
pub(crate) fn layer() -> Watch {
    Watch
}

/// Everything seen so far, errors first, most frequent first.
pub(super) fn seen() -> Vec<Kind> {
    let mut kinds = SEEN.lock().unwrap_or_else(PoisonError::into_inner).clone();
    kinds.sort_by_key(|kind| (!kind.is_error, std::cmp::Reverse(kind.count)));
    kinds
}

#[derive(Debug)]
pub(crate) struct Watch;

impl<S: Subscriber> Layer<S> for Watch {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let level = *event.metadata().level();
        if level > Level::WARN {
            return; // info and below: `Level` orders the severe ones first
        }
        let mut line = Line::default();
        event.record(&mut line);
        let target = event.metadata().target();

        let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(kind) = seen
            .iter_mut()
            .find(|k| k.message == line.message && k.target == target)
        {
            kind.count += 1;
        } else if seen.len() < MAX_KINDS {
            seen.push(Kind {
                is_error: level == Level::ERROR,
                target: target.to_owned(),
                message: line.message,
                first_fields: line.fields,
                count: 1,
            });
        }
    }
}

#[derive(Default)]
struct Line {
    message: String,
    fields: String,
}

impl Visit for Line {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            let _ = write!(self.message, "{value:?}");
        } else if field.name().starts_with("log.") {
            // A dependency's `log` record, bridged into `tracing`: these are
            // its source file, line and module — noise in a summary.
        } else {
            if !self.fields.is_empty() {
                self.fields.push(' ');
            }
            let _ = write!(self.fields, "{}={value:?}", field.name());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracing_subscriber::layer::SubscriberExt as _;

    #[test]
    fn warnings_and_errors_are_counted_by_kind_and_info_is_not() {
        let subscriber = tracing_subscriber::registry().with(layer());
        tracing::subscriber::with_default(subscriber, || {
            tracing::info!("log_watch test: chatter");
            tracing::warn!(n = 1, "log_watch test: a warning");
            tracing::warn!(n = 2, "log_watch test: a warning");
            tracing::error!(what = "disk", "log_watch test: an error");
        });

        // Other tests may log too (the store is process-wide): look only
        // at this test's own lines.
        let mine: Vec<Kind> = seen()
            .into_iter()
            .filter(|k| k.message.starts_with("log_watch test"))
            .collect();
        assert_eq!(mine.len(), 2);
        assert!(mine[0].is_error, "errors sort first");
        assert_eq!(mine[0].first_fields, "what=\"disk\"");
        assert_eq!((mine[1].count, mine[1].first_fields.as_str()), (2, "n=1"));
    }
}
