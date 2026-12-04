//! Keyboard shortcuts (features/0038): what each command is bound to, kept
//! in the config, and the one check every handler makes ([`pressed`]).
//!
//! Some keys are not anyone's to bind ([`reserved`]): Escape (back, close,
//! leave full screen), Tab and Enter (moving between and pressing
//! controls), Backspace and Delete (they clear a shortcut while one is
//! being set), and the dev build's F1–F4. The arrows inside a focused
//! list, menu or slider are that control's own, whatever is bound here.

use std::collections::BTreeMap;

use eframe::egui::{self, Event, Key, Modifiers};

/// Something a shortcut can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Command {
    PlayPause,
    SkipBack,
    SkipForward,
    PreviousChapter,
    NextChapter,
    NextEpisode,
    SkipIntro,
    Fullscreen,
    VolumeUp,
    VolumeDown,
    Mute,
    NextSubtitles,
    SubtitlesEarlier,
    SubtitlesLater,
    QuickSearch,
    SearchPage,
    Back,
    Forward,
}

/// The group a command is listed under in Settings → Shortcuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    Playback,
    Sound,
    Anywhere,
}

impl Group {
    pub(crate) const ALL: [Self; 3] = [Self::Playback, Self::Sound, Self::Anywhere];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Playback => "Playback",
            Self::Sound => "Sound and subtitles",
            Self::Anywhere => "Anywhere",
        }
    }
}

/// Every command's name in the config is `snake_case`, as every name there
/// is: a name typed as `next-chapter` or `next.chapter` stops the build
/// here, rather than reaching everyone's file, where only a migration could
/// change it again. (An unnamed `const` is always evaluated; a named one
/// only where it is used.)
const _: () = {
    let mut i = 0;
    while i < Command::ALL.len() {
        assert!(
            is_snake_case(Command::ALL[i].id()),
            "a command's name in the config must be snake_case (Command::id)"
        );
        i += 1;
    }
};

/// Lower-case letters and digits in words joined by single `_`s: `play_pause`.
const fn is_snake_case(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes[0] == b'_' || bytes[bytes.len() - 1] == b'_' {
        return false;
    }
    let mut i = 0;
    while i < bytes.len() {
        let ok = match bytes[i] {
            b'a'..=b'z' | b'0'..=b'9' => true,
            b'_' => bytes[i - 1] != b'_',
            _ => false,
        };
        if !ok {
            return false;
        }
        i += 1;
    }
    true
}

impl Command {
    pub(crate) const ALL: [Self; 18] = [
        Self::PlayPause,
        Self::SkipBack,
        Self::SkipForward,
        Self::PreviousChapter,
        Self::NextChapter,
        Self::NextEpisode,
        Self::SkipIntro,
        Self::Fullscreen,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::Mute,
        Self::NextSubtitles,
        Self::SubtitlesEarlier,
        Self::SubtitlesLater,
        Self::QuickSearch,
        Self::SearchPage,
        Self::Back,
        Self::Forward,
    ];

    /// Its row's name in Settings → Shortcuts.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::PlayPause => "Play or pause",
            Self::SkipBack => "Skip back",
            Self::SkipForward => "Skip forward",
            Self::PreviousChapter => "Previous chapter",
            Self::NextChapter => "Next chapter",
            Self::NextEpisode => "Next episode",
            Self::SkipIntro => "Skip intro or credits",
            Self::Fullscreen => "Full screen",
            Self::VolumeUp => "Volume up",
            Self::VolumeDown => "Volume down",
            Self::Mute => "Mute",
            Self::NextSubtitles => "Next subtitles",
            Self::SubtitlesEarlier => "Subtitles earlier",
            Self::SubtitlesLater => "Subtitles later",
            Self::QuickSearch => "Quick search",
            Self::SearchPage => "Search page",
            Self::Back => "Back",
            Self::Forward => "Forward",
        }
    }

    /// Its row's icon.
    pub(crate) fn icon(self) -> char {
        use crate::widgets::icon::lucide;
        match self {
            Self::PlayPause => lucide::PLAY,
            Self::SkipBack => lucide::REWIND,
            Self::SkipForward => lucide::FAST_FORWARD,
            Self::PreviousChapter => lucide::SKIP_BACK,
            Self::NextChapter => lucide::SKIP_FORWARD,
            Self::NextEpisode => lucide::STEP_FORWARD,
            Self::SkipIntro => lucide::CHEVRONS_RIGHT,
            Self::Fullscreen => lucide::MAXIMIZE,
            Self::VolumeUp => lucide::VOLUME_2,
            Self::VolumeDown => lucide::VOLUME_1,
            Self::Mute => lucide::VOLUME_X,
            Self::NextSubtitles => lucide::CAPTIONS,
            Self::SubtitlesEarlier => lucide::ARROW_LEFT_TO_LINE,
            Self::SubtitlesLater => lucide::ARROW_RIGHT_TO_LINE,
            Self::QuickSearch => lucide::SEARCH,
            Self::SearchPage => lucide::TEXT_SEARCH,
            Self::Back => lucide::ARROW_LEFT,
            Self::Forward => lucide::ARROW_RIGHT,
        }
    }

    /// The name it is kept under in the config, `snake_case` like every
    /// name there (checked when compiling, above `impl Command`):
    /// changed only with a migration, so a renamed row keeps its shortcuts.
    const fn id(self) -> &'static str {
        match self {
            Self::PlayPause => "play_pause",
            Self::SkipBack => "skip_back",
            Self::SkipForward => "skip_forward",
            Self::PreviousChapter => "previous_chapter",
            Self::NextChapter => "next_chapter",
            Self::NextEpisode => "next_episode",
            Self::SkipIntro => "skip_intro",
            Self::Fullscreen => "fullscreen",
            Self::VolumeUp => "volume_up",
            Self::VolumeDown => "volume_down",
            Self::Mute => "mute",
            Self::NextSubtitles => "next_subtitles",
            Self::SubtitlesEarlier => "subtitles_earlier",
            Self::SubtitlesLater => "subtitles_later",
            Self::QuickSearch => "quick_search",
            Self::SearchPage => "search_page",
            Self::Back => "back",
            Self::Forward => "forward",
        }
    }

    pub(crate) fn group(self) -> Group {
        match self {
            Self::VolumeUp
            | Self::VolumeDown
            | Self::Mute
            | Self::NextSubtitles
            | Self::SubtitlesEarlier
            | Self::SubtitlesLater => Group::Sound,
            Self::QuickSearch | Self::SearchPage | Self::Back | Self::Forward => Group::Anywhere,
            _ => Group::Playback,
        }
    }

    /// What it is bound to until changed: the player's as in mpv, the rest
    /// as in a browser.
    fn default(self) -> Shortcut {
        let key = |key| Shortcut::new(key, false, false, false);
        let alt = |key| Shortcut::new(key, false, false, true);
        match self {
            Self::PlayPause => key(Key::Space),
            Self::SkipBack => key(Key::ArrowLeft),
            Self::SkipForward => key(Key::ArrowRight),
            Self::PreviousChapter => key(Key::PageUp),
            Self::NextChapter => key(Key::PageDown),
            Self::NextEpisode => Shortcut::new(Key::N, false, true, false),
            Self::SkipIntro => key(Key::S),
            Self::Fullscreen => key(Key::F),
            Self::VolumeUp => key(Key::ArrowUp),
            Self::VolumeDown => key(Key::ArrowDown),
            Self::Mute => key(Key::M),
            Self::NextSubtitles => key(Key::C),
            Self::SubtitlesEarlier => key(Key::Z),
            Self::SubtitlesLater => key(Key::X),
            Self::QuickSearch => Shortcut::new(Key::F, true, false, false),
            Self::SearchPage => Shortcut::new(Key::F, true, true, false),
            Self::Back => alt(Key::ArrowLeft),
            Self::Forward => alt(Key::ArrowRight),
        }
    }
}

/// A key with the modifiers held for it. Ctrl is the platform's command
/// key (⌘ on a Mac). The modifiers are bits of one byte ([`CTRL`],
/// [`SHIFT`], [`ALT`]), which keeps [`Keymap`], and the settings it is part
/// of, small enough to copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shortcut {
    key: Key,
    held: u8,
}

const CTRL: u8 = 1;
const SHIFT: u8 = 2;
const ALT: u8 = 4;

impl Shortcut {
    fn new(key: Key, ctrl: bool, shift: bool, alt: bool) -> Self {
        let bit = |on: bool, bit: u8| if on { bit } else { 0 };
        Self {
            key,
            held: bit(ctrl, CTRL) | bit(shift, SHIFT) | bit(alt, ALT),
        }
    }

    const fn holds(self, modifier: u8) -> bool {
        self.held & modifier != 0
    }

    /// The key pressed with these modifiers. Shift is left out for a
    /// symbol: many layouts need it to type "/" or "[" at all.
    pub(crate) fn of(key: Key, modifiers: Modifiers) -> Self {
        let symbol = matches!(
            key,
            Key::Slash
                | Key::Backslash
                | Key::Comma
                | Key::Period
                | Key::Semicolon
                | Key::Colon
                | Key::Minus
                | Key::Plus
                | Key::Equals
                | Key::OpenBracket
                | Key::CloseBracket
                | Key::OpenCurlyBracket
                | Key::CloseCurlyBracket
                | Key::Backtick
                | Key::Quote
                | Key::Pipe
                | Key::Questionmark
                | Key::Exclamationmark
        );
        Self::new(
            key,
            modifiers.ctrl || modifiers.command,
            modifiers.shift && !symbol,
            modifiers.alt,
        )
    }

    fn matches(self, key: Key, modifiers: Modifiers) -> bool {
        self == Self::of(key, modifiers)
    }

    /// Held with Ctrl or Alt: such a shortcut works while a field is being
    /// typed into; a plain key would type instead.
    fn chord(self) -> bool {
        self.holds(CTRL | ALT)
    }

    /// One key cap a key held: Ctrl, Shift, F; or Alt, ←.
    pub(crate) fn caps(self) -> Vec<&'static str> {
        let mut caps: Vec<&str> = [(CTRL, "Ctrl"), (SHIFT, "Shift"), (ALT, "Alt")]
            .into_iter()
            .filter(|(modifier, _)| self.holds(*modifier))
            .map(|(_, name)| name)
            .collect();
        caps.push(match self.key {
            Key::ArrowLeft => "←",
            Key::ArrowRight => "→",
            Key::ArrowUp => "↑",
            Key::ArrowDown => "↓",
            Key::PageUp => "Page Up",
            Key::PageDown => "Page Down",
            key => key.symbol_or_name(),
        });
        caps
    }

    /// As said: "Ctrl+Shift+F", "Alt+←".
    pub(crate) fn label(self) -> String {
        self.caps().join("+")
    }

    /// As kept in the config, by egui's names: "Ctrl+Shift+F", "Alt+Left".
    fn saved(self) -> String {
        self.with_modifiers(self.key.name())
    }

    fn with_modifiers(self, key: &str) -> String {
        let mut words = String::new();
        for (modifier, name) in [(CTRL, "Ctrl+"), (SHIFT, "Shift+"), (ALT, "Alt+")] {
            if self.holds(modifier) {
                words.push_str(name);
            }
        }
        words + key
    }

    /// One kept in the config; `None` if it isn't one.
    fn parse(words: &str) -> Option<Self> {
        let (modifiers, key) = words.rsplit_once('+').unwrap_or(("", words));
        let mut shortcut = Self::new(Key::from_name(key)?, false, false, false);
        for modifier in modifiers.split('+').filter(|m| !m.is_empty()) {
            shortcut.held |= match modifier {
                "Ctrl" => CTRL,
                "Shift" => SHIFT,
                "Alt" => ALT,
                _ => return None,
            };
        }
        Some(shortcut)
    }
}

/// Keys no command can be bound to (see the module's comment).
pub(crate) fn reserved(key: Key) -> bool {
    matches!(
        key,
        Key::Escape
            | Key::Tab
            | Key::Enter
            | Key::Backspace
            | Key::Delete
            | Key::F1
            | Key::F2
            | Key::F3
            | Key::F4
    )
}

/// How many shortcuts one command can have: its own and one more.
pub(crate) const SLOTS: usize = 2;

/// Every command's shortcuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Keymap([[Option<Shortcut>; SLOTS]; Command::ALL.len()]);

impl Default for Keymap {
    fn default() -> Self {
        let mut map = Self([[None; SLOTS]; Command::ALL.len()]);
        for command in Command::ALL {
            map.reset(command);
        }
        map
    }
}

impl Keymap {
    fn at(command: Command) -> usize {
        Command::ALL
            .iter()
            .position(|c| *c == command)
            .unwrap_or_default()
    }

    /// `command`'s shortcuts, in their slots.
    pub(crate) fn of(&self, command: Command) -> [Option<Shortcut>; SLOTS] {
        self.0[Self::at(command)]
    }

    /// Binds `slot` of `command` to `shortcut` (`None` removes it). One
    /// another command has too is kept on both, and shown as a clash
    /// ([`Self::sharing`]) for the user to settle.
    pub(crate) fn bind(&mut self, command: Command, slot: usize, shortcut: Option<Shortcut>) {
        if let Some(kept) = self.0[Self::at(command)].get_mut(slot) {
            *kept = shortcut;
        }
    }

    /// The other commands bound to `shortcut` too.
    pub(crate) fn sharing(&self, command: Command, shortcut: Shortcut) -> Vec<Command> {
        Command::ALL
            .into_iter()
            .filter(|other| *other != command && self.of(*other).contains(&Some(shortcut)))
            .collect()
    }

    fn reset(&mut self, command: Command) {
        let mut slots = [None; SLOTS];
        slots[0] = Some(command.default());
        self.0[Self::at(command)] = slots;
    }

    /// From the config: the commands it names, the rest at their defaults.
    pub(crate) fn from_config(kept: &BTreeMap<String, Vec<String>>) -> Self {
        let mut map = Self::default();
        for command in Command::ALL {
            if let Some(words) = kept.get(command.id()) {
                let mut slots = [None; SLOTS];
                for (slot, shortcut) in slots
                    .iter_mut()
                    .zip(words.iter().filter_map(|w| Shortcut::parse(w)))
                {
                    *slot = Some(shortcut);
                }
                map.0[Self::at(command)] = slots;
            }
        }
        map
    }

    /// For the config: every command, defaults too, so a default changed
    /// in a later Koi doesn't move a shortcut someone is used to. A command
    /// added later isn't in an older file, and gets its default.
    pub(crate) fn to_config(self) -> BTreeMap<String, Vec<String>> {
        Command::ALL
            .into_iter()
            .map(|command| {
                let words = self
                    .of(command)
                    .iter()
                    .flatten()
                    .map(|s| s.saved())
                    .collect();
                (command.id().to_owned(), words)
            })
            .collect()
    }
}

fn keymap_id() -> egui::Id {
    egui::Id::unique("keymap")
}

fn capturing_id() -> egui::Id {
    egui::Id::unique("keymap-capturing")
}

/// The shortcuts in use from now on.
pub(crate) fn install(ctx: &egui::Context, keymap: Keymap) {
    ctx.data_mut(|d| d.insert_temp(keymap_id(), keymap));
}

/// A shortcut is being set: no command acts on this frame's keys, or the
/// next's.
pub(crate) fn capture(ctx: &egui::Context) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(capturing_id(), pass));
}

pub(crate) fn capturing(ctx: &egui::Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<u64>(capturing_id()))
        .is_some_and(|at| at + 1 >= pass)
}

/// Whether one of `command`'s shortcuts was pressed on this frame. Taken
/// (consumed), so nothing else acts on that key too. A plain key does
/// nothing while a field is being typed into.
pub(crate) fn pressed(ctx: &egui::Context, command: Command) -> bool {
    if capturing(ctx) {
        return false;
    }
    let keymap: Keymap = ctx.data(|d| d.get_temp(keymap_id())).unwrap_or_default();
    let typing = ctx.egui_wants_keyboard_input();
    keymap
        .of(command)
        .into_iter()
        .flatten()
        .filter(|shortcut| !typing || shortcut.chord())
        .any(|shortcut| ctx.input_mut(|i| take(i, shortcut)))
}

/// Takes the first press of `shortcut` from this frame's input. Exactly
/// these modifiers: Ctrl+F is not Ctrl+Shift+F.
fn take(input: &mut egui::InputState, shortcut: Shortcut) -> bool {
    let mut found = false;
    input.events.retain(|event| {
        let hit = !found
            && matches!(event, Event::Key { key, pressed: true, modifiers, .. }
                if shortcut.matches(*key, *modifiers));
        found |= hit;
        !hit
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is kept reads back as it was, and every command is kept, so a
    /// changed default doesn't move a shortcut someone has.
    #[test]
    fn shortcuts_are_kept_and_read_back() {
        let mut keymap = Keymap::default();
        assert_eq!(keymap.to_config().len(), Command::ALL.len());
        let chord = Shortcut::new(Key::ArrowLeft, true, true, true);
        assert_eq!(Shortcut::parse(&chord.saved()), Some(chord));
        keymap.bind(Command::Mute, 1, Some(chord));
        let kept = keymap.to_config();
        assert_eq!(
            kept.get("mute"),
            Some(&vec!["M".to_owned(), "Ctrl+Shift+Alt+Left".to_owned()])
        );
        assert_eq!(Keymap::from_config(&kept), keymap);
        assert_eq!(Shortcut::parse("Hyper+M"), None);
    }

    /// A shortcut given to a second command stays on the first too, and
    /// each is told of the other.
    #[test]
    fn a_shared_shortcut_is_a_clash() {
        let mut keymap = Keymap::default();
        let m = Shortcut::new(Key::M, false, false, false);
        assert_eq!(keymap.sharing(Command::Mute, m), vec![]);
        keymap.bind(Command::Fullscreen, 1, Some(m));
        assert_eq!(keymap.sharing(Command::Mute, m), vec![Command::Fullscreen]);
        assert_eq!(keymap.sharing(Command::Fullscreen, m), vec![Command::Mute]);
    }
}
