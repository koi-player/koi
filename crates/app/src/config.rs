//! The app's side of the settings. The files themselves, their format,
//! versions and migrations are `koi_config`'s; here is what needs the
//! app's own types: [`Prefs`], the choices the Settings screen shows and
//! changes, and how they map to what is kept.

use std::path::PathBuf;

pub(crate) use koi_config::{
    ACCOUNT_VAR, APP_NAME, AUTOPLAY_MAX, AUTOPLAY_STEP, Account, AppPaths, Config, DiscordPrefs,
    EQ_BANDS, Equalizer, ItemView, Motion, OFFICIAL, PORTABLE_MARKER, SearchButton, Speakers,
    SubtitleColour, SubtitleEdge, SubtitleMode, SubtitleSize, UpdateChannel, WINDOW_VAR,
    credential_service, next_window, now,
};

mod audio;

pub(crate) use audio::{
    AUDIO_DELAY_MAX, AUDIO_DELAY_STEP, MAX_VOLUMES, band, max_volume, output_name,
};

/// A portable build's `data` folder (beside the program), or `None` for an
/// installed one. Looked up on the disk once, in `main` before the window
/// exists; after that it is a read from memory (Settings asks every frame).
pub(crate) fn portable_data() -> Option<PathBuf> {
    static DATA: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        crate::ui_thread::must_not_block("looking for the portable marker");
        let program = std::env::current_exe().ok()?;
        let folder = program.parent()?;
        folder
            .join(PORTABLE_MARKER)
            .is_file()
            .then(|| folder.join("data"))
    })
    .clone()
}

/// The languages Settings offers for subtitles: a name, and the codes a
/// file may mark a track with (ISO 639-2, both forms, and 639-1) — every
/// language Jellyfin names ([`crate::languages`]).
pub(crate) const LANGUAGES: &[(&str, &[&str])] = crate::languages::ALL;

/// How plain-text subtitles look, together: what the player is given.
/// The default is white words with a black outline, as most players have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SubtitleLook {
    pub(crate) colour: SubtitleColour,
    pub(crate) edge: SubtitleEdge,
    pub(crate) edge_colour: SubtitleColour,
    pub(crate) bold: bool,
}

impl Default for SubtitleLook {
    fn default() -> Self {
        Self {
            colour: SubtitleColour::White,
            edge: SubtitleEdge::Outline,
            edge_colour: SubtitleColour::Black,
            bold: false,
        }
    }
}

impl SubtitleLook {
    /// The player's style for it.
    pub(crate) fn player(self) -> crate::player::SubStyle {
        use crate::player::SubEdge;
        crate::player::SubStyle {
            color: self.colour.rgb(),
            edge: match self.edge {
                SubtitleEdge::None => SubEdge::None,
                SubtitleEdge::Outline => SubEdge::Outline,
                SubtitleEdge::Shadow => SubEdge::Shadow,
                SubtitleEdge::Box => SubEdge::Box,
            },
            edge_color: self.edge_colour.rgb(),
            bold: self.bold,
            // A look of one's own is wanted on every subtitle; the default
            // leaves styled ones as their authors made them.
            restyle: self != Self::default(),
        }
    }
}

/// The user's choices the shell's settings page shows and changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools, reason = "independent on/off settings")]
pub(crate) struct Prefs {
    pub(crate) search_button: SearchButton,
    pub(crate) item_view: ItemView,
    /// Which sites' ratings show, on Home and the player and on a card.
    pub(crate) ratings: crate::ratings::Choice,
    /// How frosted the glass is, of 100: `0` clear, `100` frosted.
    pub(crate) glass: u8,
    /// What the player does at an intro, recap or credits.
    pub(crate) skip: crate::segments::SkipMode,
    /// Which releases the updater offers.
    pub(crate) updates: api::releases::Channel,
    /// Look for an update when Koi starts.
    pub(crate) check_updates: bool,
    /// The picture quality films play at; the player's
    /// quality panel changes the same setting.
    pub(crate) quality: crate::quality::Quality,
    /// Discord Rich Presence.
    pub(crate) discord: DiscordPrefs,
    /// How much the app animates.
    pub(crate) motion: crate::ui::motion::Setting,
    /// When the next episode starts by itself.
    pub(crate) next_episode: koi_config::NextEpisode,
    /// How many seconds the countdown over the credits is, 0 to [`AUTOPLAY_MAX`].
    pub(crate) autoplay_seconds: u32,
    /// What to watch next over the credits.
    pub(crate) credits_view: bool,
    /// "Ends at 21:47", on a pill between the player's two groups of
    /// controls.
    pub(crate) show_ends_at: bool,
    /// The channels the player sends to the sound output.
    pub(crate) speakers: Speakers,
    /// The sound output by mpv's name for it; empty follows the system.
    pub(crate) audio_device: &'static str,
    /// How much later the sound plays than the picture, in milliseconds.
    pub(crate) audio_delay_ms: i32,
    /// Dolby and DTS sent untouched, for a receiver.
    pub(crate) passthrough: bool,
    /// Dialogue raised in a mix down to stereo.
    pub(crate) clearer_voices: bool,
    /// The equalizer's shape, and the custom one's bands (kept while
    /// another is chosen).
    pub(crate) equalizer: Equalizer,
    pub(crate) bands: [i8; EQ_BANDS],
    /// Films and episodes brought to about the same loudness.
    pub(crate) even_loudness: bool,
    /// Loud scenes quieter, quiet ones louder.
    pub(crate) night_mode: bool,
    /// The audio language a video starts with (an index into
    /// [`LANGUAGES`]); `None` for the video's own default track.
    pub(crate) audio_language: Option<usize>,
    /// How far the volume goes, one of [`MAX_VOLUMES`].
    pub(crate) max_volume: u32,
    /// Which subtitles, in which language (an index into [`LANGUAGES`]),
    /// how large.
    pub(crate) subtitles: SubtitleMode,
    pub(crate) subtitle_language: usize,
    pub(crate) subtitle_size: SubtitleSize,
    /// In that language, closed captions (SDH) before plain subtitles.
    pub(crate) subtitle_sdh: bool,
    /// How plain-text subtitles look.
    pub(crate) subtitle_look: SubtitleLook,
    /// How big the cover art is, everywhere.
    pub(crate) poster_size: crate::poster_size::PosterSize,
    /// How large text is, everywhere.
    pub(crate) text_size: crate::text_size::TextSize,
    /// Dark, light or Windows' mode.
    pub(crate) appearance: crate::appearance::Mode,
    /// The keyboard shortcuts.
    pub(crate) keys: crate::keys::Keymap,
}

impl Prefs {
    /// The subtitles a film starts with, for `tracks`.
    pub(crate) fn subtitle_preference(&self) -> crate::tracks::Preference {
        match self.subtitles {
            SubtitleMode::Server => crate::tracks::Preference::Server,
            SubtitleMode::Language => crate::tracks::Preference::Language {
                language: self.subtitle_language,
                sdh: self.subtitle_sdh,
            },
            SubtitleMode::Off => crate::tracks::Preference::Off,
        }
    }
}

/// The design system's motion setting for the one kept.
pub(crate) fn motion(kept: Motion) -> crate::ui::motion::Setting {
    use crate::ui::motion::Setting;
    match kept {
        Motion::System => Setting::System,
        Motion::Full => Setting::Full,
        Motion::Reduced => Setting::Reduced,
        Motion::Off => Setting::Off,
    }
}

fn kept_motion(setting: crate::ui::motion::Setting) -> Motion {
    use crate::ui::motion::Setting;
    match setting {
        Setting::System => Motion::System,
        Setting::Full => Motion::Full,
        Setting::Reduced => Motion::Reduced,
        Setting::Off => Motion::Off,
    }
}

/// The updater's channel for the one kept.
pub(crate) fn channel(kept: UpdateChannel) -> api::releases::Channel {
    match kept {
        UpdateChannel::Stable => api::releases::Channel::Stable,
        UpdateChannel::Beta => api::releases::Channel::Beta,
    }
}

fn kept_channel(channel: api::releases::Channel) -> UpdateChannel {
    match channel {
        api::releases::Channel::Stable => UpdateChannel::Stable,
        api::releases::Channel::Beta => UpdateChannel::Beta,
    }
}

/// Keeps the ratings Settings shows. The sites go to this account, as its
/// own, once they differ from what it showed; with no account they are the
/// default. Asked for everywhere, they become the default and every
/// account's own are dropped, so all follow it. Nothing unchanged is
/// written, so an account that never chose keeps following the default.
fn keep_ratings(config: &mut Config, choice: crate::ratings::Choice) {
    let sites = choice.sites();
    if choice.everywhere || config.active().is_none() {
        config.browsing.ratings = sites;
        if choice.everywhere {
            for account in config.account.values_mut() {
                account.ratings.sites = None;
            }
        }
    } else {
        let account = &config.account_prefs().ratings;
        if account.sites.as_ref().unwrap_or(&config.browsing.ratings) != &sites {
            config.set_account_prefs(|account| account.ratings.sites = Some(sites));
        }
    }
    let account = &config.account_prefs().ratings;
    if (account.community, account.critic) != (choice.community, choice.critic) {
        config.set_account_prefs(|account| {
            account.ratings.community = choice.community;
            account.ratings.critic = choice.critic;
        });
    }
}

/// What the app reads from and writes to the [`Config`] in its own terms.
pub(crate) trait ConfigPrefs {
    /// How plain-text subtitles look.
    fn subtitle_look(&self) -> SubtitleLook;
    /// The choices the settings page shows.
    fn prefs(&self) -> Prefs;
    fn set_prefs(&mut self, prefs: Prefs);
}

impl ConfigPrefs for Config {
    fn subtitle_look(&self) -> SubtitleLook {
        let subtitles = &self.subtitles;
        SubtitleLook {
            colour: subtitles.colour,
            edge: subtitles.edge.style,
            edge_colour: subtitles.edge.colour,
            bold: subtitles.bold,
        }
    }

    fn prefs(&self) -> Prefs {
        let (look, playback, subtitles) = (&self.appearance, &self.playback, &self.subtitles);
        Prefs {
            search_button: self.browsing.search_button,
            item_view: self.browsing.item_view,
            ratings: crate::ratings::Choice::from_config(
                &self.browsing.ratings,
                &self.account_prefs().ratings,
            ),
            glass: crate::ui::material::to_u8(look.glass.intensity.clamp(0.0, 1.0) * 100.0),
            skip: playback.skip,
            updates: channel(self.updates.channel),
            check_updates: self.updates.check,
            quality: playback.quality,
            discord: self.discord.prefs(),
            motion: motion(look.motion),
            next_episode: playback.autoplay.start,
            autoplay_seconds: self.autoplay_secs(),
            credits_view: playback.credits_view,
            show_ends_at: playback.show_ends_at,
            speakers: self.audio.speakers,
            audio_device: output_name(&self.audio.device),
            audio_delay_ms: self.audio.delay_ms.clamp(-AUDIO_DELAY_MAX, AUDIO_DELAY_MAX),
            passthrough: self.audio.passthrough,
            clearer_voices: self.audio.clearer_voices,
            equalizer: self.audio.equalizer,
            bands: self.audio.bands.map(band),
            even_loudness: self.audio.even_loudness,
            night_mode: self.audio.night_mode,
            audio_language: crate::languages::position(&self.audio.language),
            max_volume: max_volume(self.audio.max_volume),
            subtitles: subtitles.mode,
            subtitle_language: crate::languages::position(&subtitles.language)
                .unwrap_or_else(crate::languages::english),
            subtitle_size: subtitles.size,
            subtitle_sdh: subtitles.sdh,
            subtitle_look: self.subtitle_look(),
            poster_size: look.poster_size,
            text_size: look.text_size,
            appearance: look.theme,
            keys: crate::keys::Keymap::from_config(&self.keys),
        }
    }

    fn set_prefs(&mut self, prefs: Prefs) {
        self.browsing.search_button = prefs.search_button;
        self.browsing.item_view = prefs.item_view;
        keep_ratings(self, prefs.ratings);
        self.updates.channel = kept_channel(prefs.updates);
        self.updates.check = prefs.check_updates;
        self.discord.set_prefs(prefs.discord);
        self.keys = prefs.keys.to_config();

        let look = &mut self.appearance;
        look.glass.intensity = f32::from(prefs.glass.min(100)) / 100.0;
        look.motion = kept_motion(prefs.motion);
        look.poster_size = prefs.poster_size;
        look.text_size = prefs.text_size;
        look.theme = prefs.appearance;

        let playback = &mut self.playback;
        playback.skip = prefs.skip;
        playback.quality = prefs.quality;
        playback.autoplay.start = prefs.next_episode;
        playback.autoplay.countdown = prefs.autoplay_seconds;
        playback.credits_view = prefs.credits_view;
        playback.show_ends_at = prefs.show_ends_at;

        let audio = &mut self.audio;
        audio.speakers = prefs.speakers;
        prefs.audio_device.clone_into(&mut audio.device);
        audio.delay_ms = prefs
            .audio_delay_ms
            .clamp(-AUDIO_DELAY_MAX, AUDIO_DELAY_MAX);
        audio.passthrough = prefs.passthrough;
        audio.clearer_voices = prefs.clearer_voices;
        audio.equalizer = prefs.equalizer;
        audio.bands = prefs.bands.map(band);
        audio.even_loudness = prefs.even_loudness;
        audio.night_mode = prefs.night_mode;
        prefs
            .audio_language
            .and_then(|at| LANGUAGES.get(at))
            .map_or("", |(_, codes)| codes[0])
            .clone_into(&mut audio.language);
        audio.max_volume = max_volume(prefs.max_volume);

        let subtitles = &mut self.subtitles;
        subtitles.mode = prefs.subtitles;
        LANGUAGES
            .get(prefs.subtitle_language)
            .map_or("eng", |(_, codes)| codes[0])
            .clone_into(&mut subtitles.language);
        subtitles.size = prefs.subtitle_size;
        subtitles.sdh = prefs.subtitle_sdh;
        subtitles.colour = prefs.subtitle_look.colour;
        subtitles.edge.style = prefs.subtitle_look.edge;
        subtitles.edge.colour = prefs.subtitle_look.edge_colour;
        subtitles.bold = prefs.subtitle_look.bold;
    }
}

/// A human-readable device name for the dashboard (e.g. the host name).
pub(crate) fn device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "Koi Desktop".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shape plays its own bands; Custom plays the person's, held within
    /// what the equalizer takes, even when edited by hand past it.
    #[test]
    fn the_equalizer_plays_the_shape_or_the_custom_bands_in_range() {
        let mut prefs = Prefs {
            bands: [40, -40, 0, 0, 0, 3],
            ..Prefs::default()
        };
        assert_eq!(prefs.gains(), [0; EQ_BANDS], "off is flat");
        prefs.equalizer = Equalizer::MoreBass;
        assert_eq!(prefs.gains(), [6, 4, 0, 0, 0, 0]);
        prefs.equalizer = Equalizer::Custom;
        assert_eq!(prefs.gains(), [12, -12, 0, 0, 0, 3]);
    }

    /// Every choice Settings makes is kept as it was made, through the
    /// file's own types.
    #[test]
    fn prefs_survive_the_config() {
        let mut config = Config::default();
        let mut prefs = config.prefs();
        prefs.autoplay_seconds = 0;
        prefs.motion = crate::ui::motion::Setting::Reduced;
        prefs.updates = api::releases::Channel::Beta;
        prefs.glass = 40;
        config.set_prefs(prefs);
        assert_eq!(config.prefs(), prefs);
    }

    /// A change to the sites is the account's own; "everywhere" makes it
    /// every account's.
    #[test]
    fn ratings_are_per_account_until_made_the_default() {
        use koi_config::RatingSource::Letterboxd;
        let mut config = Config::default();
        config.device.active_account = Some("a".to_owned());
        config
            .account
            .insert("b".to_owned(), koi_config::AccountPrefs::default());
        let mut prefs = config.prefs();
        assert!(!prefs.ratings.own);
        prefs.ratings.toggle(Letterboxd);
        config.set_prefs(prefs);
        assert!(config.prefs().ratings.own);
        assert!(config.prefs().ratings.is_on(Letterboxd));
        assert!(!config.browsing.ratings.on.contains(&Letterboxd));

        let mut prefs = config.prefs();
        prefs.ratings.everywhere = true;
        config.set_prefs(prefs);
        assert!(config.browsing.ratings.on.contains(&Letterboxd));
        assert!(config.account.values().all(|a| a.ratings.sites.is_none()));
        assert!(!config.prefs().ratings.own);
    }
}
