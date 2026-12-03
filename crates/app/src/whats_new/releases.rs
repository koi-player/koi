//! What each version's What's new says: newest first. Written by hand for
//! each release, following `.claude/skills/whats-new/SKILL.md`: at most
//! five highlights, each a title of a few words, one short line, and an
//! example to try.

/// One version's notes.
#[derive(Debug)]
pub(crate) struct Release {
    /// What the config remembers as seen: changed for each new set of
    /// notes, so they show once ("2026-12-settings"). Not the version
    /// number, which release builds set and a dev build doesn't.
    pub(crate) id: &'static str,
    pub(crate) highlights: &'static [Highlight],
}

/// One highlight: a step of the card.
#[derive(Debug)]
pub(crate) struct Highlight {
    pub(crate) icon: char,
    /// A few words, title case not used: "Settings, rebuilt".
    pub(crate) title: &'static str,
    /// One sentence, at most about fifteen words.
    pub(crate) line: &'static str,
    pub(crate) demo: super::demos::Demo,
}

/// Every version's notes, the newest first. Empty until the next
/// release's notes are written: with none, the card never opens and
/// Settings → About leaves out its row.
pub(crate) const RELEASES: &[Release] = &[];

/// The newest notes.
pub(crate) fn latest() -> Option<&'static Release> {
    RELEASES.first()
}

#[cfg(test)]
mod tests {
    use super::RELEASES;
    use crate::ui::tokens::whats_new::MOST;

    /// Every version's notes keep to the card's limits: a few highlights,
    /// each id once, so each set shows exactly once.
    #[test]
    fn each_release_has_at_most_five_highlights_and_its_own_id() {
        for release in RELEASES {
            assert!(
                (1..=MOST).contains(&release.highlights.len()),
                "{} has {} highlights",
                release.id,
                release.highlights.len()
            );
        }
        let mut ids: Vec<&str> = RELEASES.iter().map(|r| r.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), RELEASES.len());
    }
}
