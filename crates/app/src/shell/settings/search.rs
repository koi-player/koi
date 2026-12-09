//! Searching Settings, as System Settings does: a field at the top of the
//! sections, and what matches listed in place of the page. Each result
//! names its setting and the section it is in; pressing one opens that
//! section.

use eframe::egui;

use super::{
    APPEARANCE, BOLD, CHANNEL, CHECK_ON_START, COLOUR, COUNTDOWN, CREDITS_VIEW, DISCORD, EDGE,
    EDGE_COLOUR, ENDS_AT, GLASS, INVITES, ITEM_VIEW, LANGUAGE, LICENSE_KEY, LOGS, MOTION,
    NAV_LIBRARIES, NEXT_EPISODE, PAUSED, POSTER_SIZE, POSTERS, QUALITY, RESET_STYLE, SDH,
    SEARCH_BUTTON, SETUP, SKIP, Section, Shown, TEXT_SIZE, TOUR, WHATS_NEW, group, separator,
};

/// The field's hint, which also names it.
pub(crate) const HINT: &str = "Search";

/// Every setting by the name its row shows, the section it is in, and
/// other words someone might look for it by. The sections themselves are
/// found by their names too ([`found`]).
const SETTINGS: &[(&str, Section, &str)] = &[
    (
        super::profile::CHANGE_PICTURE,
        Section::Profile,
        "avatar photo",
    ),
    ("Password", Section::Profile, "sign in"),
    (
        "Sign in a device",
        Section::Profile,
        "quick connect code tv",
    ),
    ("Devices", Section::Profile, "sign out signed in"),
    (NAV_LIBRARIES, Section::Browsing, "top bar hide order"),
    (POSTERS, Section::Discord, "discord"),
    (SKIP, Section::Playback, "intro skip outro"),
    (NEXT_EPISODE, Section::Playback, "autoplay credits end"),
    (COUNTDOWN, Section::Playback, "next episode seconds"),
    (CREDITS_VIEW, Section::Playback, "end"),
    (ENDS_AT, Section::Playback, "clock finish"),
    (QUALITY, Section::Playback, "bitrate transcode"),
    (
        super::SPEAKERS,
        Section::Audio,
        "sound stereo surround 5.1 7.1 channels atmos spatial discord voices",
    ),
    (
        super::EVEN_LOUDNESS,
        Section::Audio,
        "sound normalize volume quiet",
    ),
    (super::NIGHT_MODE, Section::Audio, "sound compress dialogue"),
    (
        super::OUTPUT,
        Section::Audio,
        "sound device speakers headphones headset tv",
    ),
    (
        super::PASSTHROUGH,
        Section::Audio,
        "sound receiver hdmi spdif bitstream dolby dts atmos truehd",
    ),
    (
        super::CLEARER_VOICES,
        Section::Audio,
        "sound dialogue speech centre center",
    ),
    (
        super::EQUALIZER,
        Section::Audio,
        "sound eq bass treble vocal tone custom bands",
    ),
    (
        super::TEST_SOUND,
        Section::Audio,
        "sound play hear try preview",
    ),
    (
        super::AUDIO_DELAY,
        Section::Audio,
        "sound sync lip bluetooth offset lag",
    ),
    (LANGUAGE, Section::Audio, "sound audio track dub spoken"),
    (
        super::MAX_VOLUME,
        Section::Audio,
        "sound boost louder 150 200",
    ),
    ("Default", Section::Subtitles, "captions off"),
    (LANGUAGE, Section::Subtitles, "captions"),
    (SDH, Section::Subtitles, "sdh deaf"),
    ("Size", Section::Subtitles, "captions large small"),
    (COLOUR, Section::Subtitles, "color captions"),
    (EDGE, Section::Subtitles, "outline shadow box"),
    (EDGE_COLOUR, Section::Subtitles, "outline color"),
    (BOLD, Section::Subtitles, "heavy"),
    (RESET_STYLE, Section::Subtitles, "default"),
    (ITEM_VIEW, Section::Browsing, "card page open"),
    (SEARCH_BUTTON, Section::Browsing, "quick"),
    (POSTER_SIZE, Section::Browsing, "cards"),
    (
        super::ratings::SITES,
        Section::Ratings,
        "ratings imdb rotten tomatoes metacritic letterboxd score home card page player",
    ),
    (
        super::ratings::COMMUNITY,
        Section::Ratings,
        "ratings jellyfin tmdb imdb",
    ),
    (
        super::ratings::CRITIC,
        Section::Ratings,
        "ratings jellyfin rotten tomatoes",
    ),
    (APPEARANCE, Section::Appearance, "dark light mode"),
    (GLASS, Section::Appearance, "transparency blur"),
    (MOTION, Section::Appearance, "animation reduce"),
    (TEXT_SIZE, Section::Appearance, "font larger"),
    (DISCORD, Section::Discord, "status presence"),
    (INVITES, Section::Discord, "join"),
    (PAUSED, Section::Discord, "status"),
    (
        super::enhanced::CHECK_AGAIN,
        Section::Enhanced,
        "koi enhanced plugin server installed",
    ),
    ("Pictures and logs", Section::Storage, "cache clear disk"),
    ("Downloads", Section::Storage, "offline"),
    (
        CHECK_ON_START,
        Section::Updates,
        "startup automatic version update",
    ),
    (CHANNEL, Section::Updates, "beta stable"),
    (WHATS_NEW, Section::About, "release notes"),
    (TOUR, Section::About, "welcome"),
    (SETUP, Section::About, "first"),
    (LOGS, Section::About, "bug report"),
    ("GitHub", Section::About, "source code bug"),
    (
        super::acknowledgements::ACKNOWLEDGEMENTS,
        Section::About,
        "licences licenses open source third party credits notices",
    ),
    (LICENSE_KEY, Section::License, "buy activate"),
];

/// Every setting the search offers now, with its section.
#[cfg(test)]
pub(crate) fn every() -> impl Iterator<Item = (&'static str, Section)> {
    offered().map(|(name, section, _)| (name, section))
}

/// The settings that are on their pages now, then every shortcut's row.
/// What's new is a row only while there are notes to show.
fn offered() -> impl Iterator<Item = (&'static str, Section, &'static str)> {
    SETTINGS
        .iter()
        .copied()
        .filter(|(name, ..)| *name != WHATS_NEW || crate::whats_new::releases::latest().is_some())
        .chain(
            crate::keys::Command::ALL
                .into_iter()
                .map(|command| (command.name(), Section::Shortcuts, "shortcut key keyboard")),
        )
}

/// What `query` finds: every setting or section with each of its words in
/// its name, its section's name or its other words, case ignored. Sections
/// first, then settings, each in their own order.
pub(crate) fn found(query: &str) -> Vec<(&'static str, Section)> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let matches = |text: &str| {
        let text = text.to_lowercase();
        words.iter().all(|word| text.contains(word.as_str()))
    };
    let sections = Section::ALL
        .into_iter()
        .filter(|section| matches(section.name()))
        .map(|section| (section.name(), section));
    let settings = offered()
        .filter(|(name, section, also)| matches(&format!("{name} {} {also}", section.name())))
        .map(|(name, section, _)| (name, section));
    sections.chain(settings).collect()
}

/// The results for `query`, in one group. Returns whether one was pressed
/// (its section is then in `shown`, and its row is lit there for a moment).
/// `server` is the address of the server signed in to: Servers' settings
/// are on its page.
pub(super) fn results(ui: &mut egui::Ui, query: &str, server: &str, shown: &mut Shown) -> bool {
    let found = found(query);
    if found.is_empty() {
        group(ui, None, |ui| {
            let _ = ui.add(super::row(&format!("No results for “{}”", query.trim())));
        });
        return false;
    }
    let mut pressed = false;
    group(ui, None, |ui| {
        for (index, (name, section)) in found.iter().enumerate() {
            if index > 0 {
                separator(ui);
            }
            let row = super::row(name).icon(section.icon()).chevron(true);
            // A section found by its own name needs no "in" line.
            let row = if *name == section.name() {
                row
            } else {
                row.subtitle(section.name())
            };
            if ui.add(row).clicked() {
                pressed = true;
                if *section == Section::Servers && *name != section.name() && !server.is_empty() {
                    shown.server = Some(server.to_owned());
                } else {
                    shown.section = Some(*section);
                }
                // The setting itself is pointed out on its page; a section,
                // in the sidebar.
                crate::ui::components::list_row::flash(ui.ctx(), name);
            }
        }
    });
    pressed
}

#[cfg(test)]
mod tests {
    use super::{Section, found};

    /// Every word has to match, in any case, by name, section or other
    /// words; sections come before settings.
    #[test]
    fn a_search_finds_settings_by_any_of_their_words() {
        assert_eq!(found("  "), vec![]);
        let subtitles = found("SUBtitle");
        assert_eq!(subtitles.first(), Some(&("Subtitles", Section::Subtitles)));
        // Shortcuts are found by their names too.
        assert!(subtitles.contains(&("Next subtitles", Section::Shortcuts)));
        assert!(
            found("dark mode")
                .iter()
                .any(|(_, s)| *s == Section::Appearance)
        );
        assert_eq!(found("dark zebra"), vec![]);
    }
}
