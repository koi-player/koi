//! What the shell's menu is made of: the user's libraries, as the server
//! lists them (`GET /UserViews`), and the places they become. Pure — no
//! drawing, no I/O.

use api::BaseItemDto;

use crate::ui::components::SidebarEntry;
use crate::widgets::icon::lucide;

/// What kind of library a user view is — its `CollectionType`. Decides
/// the icon only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Movies,
    Shows,
    Music,
    MusicVideos,
    HomeVideos,
    Collections,
    Books,
    Photos,
    LiveTv,
    Playlists,
    /// Mixed content, a plain folder, or a kind this app doesn't know.
    Folder,
}

impl Kind {
    /// From Jellyfin's `CollectionType` (`"movies"`, `"tvshows"`, …).
    pub(crate) fn from_collection_type(collection_type: Option<&str>) -> Self {
        match collection_type.map(str::to_ascii_lowercase).as_deref() {
            Some("movies") => Self::Movies,
            Some("tvshows") => Self::Shows,
            Some("music") => Self::Music,
            Some("musicvideos") => Self::MusicVideos,
            Some("homevideos") => Self::HomeVideos,
            Some("boxsets") => Self::Collections,
            Some("books") => Self::Books,
            Some("photos") => Self::Photos,
            Some("livetv") => Self::LiveTv,
            Some("playlists") => Self::Playlists,
            _ => Self::Folder,
        }
    }

    pub(crate) fn icon(self) -> char {
        match self {
            Self::Movies => lucide::FILM,
            Self::Shows => lucide::TV,
            Self::Music => lucide::MUSIC,
            Self::MusicVideos => lucide::LIST_VIDEO,
            Self::HomeVideos => lucide::VIDEO,
            Self::Collections => lucide::LIBRARY,
            Self::Books => lucide::BOOK_OPEN,
            Self::Photos => lucide::IMAGES,
            Self::LiveTv => lucide::RADIO,
            Self::Playlists => lucide::LIST_MUSIC,
            Self::Folder => lucide::FOLDER,
        }
    }
}

/// One of the user's libraries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Library {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) kind: Kind,
    /// The library's own artwork (its `Primary` image tag), if it has one.
    /// Only a picture someone chose: Jellyfin's own collage is dropped
    /// ([`Library::with_cover`]), and Koi draws the cover from `posters`.
    pub(crate) image_tag: Option<String>,
    /// The newest few things in it that have a poster, for the cover Koi
    /// draws when the library has no picture of its own.
    pub(crate) posters: Vec<Poster>,
}

/// A poster of something in a library, for its cover.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Poster {
    pub(crate) id: String,
    /// The item's `Primary` image tag.
    pub(crate) tag: String,
    /// That image's `BlurHash`, for a blurred backdrop behind the posters.
    pub(crate) blur: Option<String>,
}

impl Poster {
    /// The item's poster, if it has one.
    pub(crate) fn of(item: &BaseItemDto) -> Option<Self> {
        let id = item.id.clone()?;
        let tag = item.image_tags.as_ref()?.primary.clone()?;
        Some(Self {
            blur: item.primary_blur_hash().map(str::to_owned),
            id,
            tag,
        })
    }
}

impl Library {
    /// The libraries in the server's order (the user's own order, set in
    /// Jellyfin's display settings). Views without an id or a name are
    /// left out: there is nothing to go to, or nothing to call it.
    pub(crate) fn from_views(views: &[BaseItemDto]) -> Vec<Self> {
        views
            .iter()
            .filter_map(|view| {
                let id = view.id.clone().filter(|id| !id.is_empty())?;
                let name = view.name.clone().filter(|name| !name.trim().is_empty())?;
                Some(Self {
                    id,
                    name,
                    kind: Kind::from_collection_type(view.collection_type.as_deref()),
                    image_tag: view
                        .image_tags
                        .as_ref()
                        .and_then(|tags| tags.primary.clone()),
                    posters: Vec::new(),
                })
            })
            .collect()
    }

    /// With what its cover is drawn from: whether its picture is its own
    /// (`false`: Jellyfin's collage), and the newest of its `items`, the
    /// few with a poster. Jellyfin's collage gives way to Koi's only when
    /// there are posters to draw it from: it is still better than a bare
    /// icon.
    pub(crate) fn with_cover(mut self, own: bool, items: &[BaseItemDto]) -> Self {
        self.posters = items
            .iter()
            .filter_map(Poster::of)
            .take(COVER_POSTERS)
            .collect();
        if !own && !self.posters.is_empty() {
            self.image_tag = None;
        }
        self
    }
}

/// How many posters a library's cover is drawn from at most.
pub(crate) const COVER_POSTERS: usize = 5;

/// The name of the first place, and of the sidebar's heading over the
/// libraries.
pub(crate) const HOME: &str = "Home";
pub(crate) const LIBRARIES: &str = "Libraries";
/// The sidebar's heading over the libraries that aren't on the top bar.
pub(crate) const MORE_LIBRARIES: &str = "More libraries";

/// The menu's entries: Home, then the libraries on the top bar (the first
/// `pinned`) under their heading, then the others under theirs; no heading
/// over none. Place 0 is Home; place `n` is library `n - 1`.
pub(crate) fn entries(libraries: &[Library], pinned: usize) -> Vec<SidebarEntry<'_>> {
    fn item(library: &Library) -> SidebarEntry<'_> {
        SidebarEntry::Item {
            icon: library.kind.icon(),
            label: library.name.as_str(),
        }
    }
    let pinned = pinned.min(libraries.len());
    let mut entries = Vec::with_capacity(libraries.len() + 3);
    entries.push(SidebarEntry::Item {
        icon: lucide::HOUSE,
        label: HOME,
    });
    let (on_bar, rest) = libraries.split_at(pinned);
    if !on_bar.is_empty() {
        entries.push(SidebarEntry::Header(LIBRARIES));
        entries.extend(on_bar.iter().map(item));
    }
    if !rest.is_empty() {
        entries.push(SidebarEntry::Header(if on_bar.is_empty() {
            LIBRARIES
        } else {
            MORE_LIBRARIES
        }));
        entries.extend(rest.iter().map(item));
    }
    entries
}

/// Where the user is: a place in the menu (0 is Home, `n` library `n - 1`),
/// the pages gone to on top of its page, the last one showing, and the
/// detail card open over that page, if one is. The card counts as a step,
/// so Back closes it and Forward opens it again, as on a website whose
/// pictures open in a box over the page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Location {
    pub(crate) place: usize,
    pub(crate) stack: Vec<Route>,
    pub(crate) card: Option<Card>,
}

/// A detail card open over the page: the item it was opened for (an
/// episode's card shows its series), and its title while it loads again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Card {
    pub(crate) id: String,
    pub(crate) title: String,
}

/// How many steps back are kept.
const HISTORY: usize = 100;

/// The way back and the way forward, as a browser keeps them: going
/// somewhere new puts where the user was on the way back and forgets the
/// way forward; going back puts it on the way forward. Every move counts —
/// a tab chosen, a page opened.
#[derive(Clone, Debug, Default)]
pub(crate) struct History {
    back: Vec<Location>,
    forward: Vec<Location>,
}

impl History {
    /// Going from `here` somewhere new.
    pub(crate) fn left(&mut self, here: Location) {
        self.back.push(here);
        if self.back.len() > HISTORY {
            self.back.remove(0);
        }
        self.forward.clear();
    }

    /// One step back from `here`: where to go, if anywhere.
    pub(crate) fn back(&mut self, here: Location) -> Option<Location> {
        let to = self.back.pop()?;
        self.forward.push(here);
        Some(to)
    }

    /// One step forward from `here`: where to go, if anywhere.
    pub(crate) fn forward(&mut self, here: Location) -> Option<Location> {
        let to = self.forward.pop()?;
        self.back.push(here);
        Some(to)
    }

    /// Where one step back would go, without going.
    pub(crate) fn behind(&self) -> Option<&Location> {
        self.back.last()
    }

    pub(crate) fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub(crate) fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }
}

/// A page gone to from a tab's page, on top of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    /// An item's detail page. `title` is shown while the item loads.
    Item { id: String, title: String },
    /// The search page — the shell draws it itself.
    Search,
    /// The settings, at one section, or (`None`) at the list of sections
    /// a narrow window shows. Choosing another section is a step in the
    /// history, so Back goes to the section, or the list, before.
    Settings(Option<super::settings::Section>),
    /// One server's page in Settings → Servers, by its address: a step
    /// into Servers, so Back leads out to the list of servers.
    Server(String),
    /// A library the top navigation leaves out (Settings → Servers), gone
    /// to from Home's "See all". The shell finds its page itself.
    Library(String),
}

/// The page the shell shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Page<'a> {
    Home,
    Library(&'a Library),
    Item { id: &'a str, title: &'a str },
    Search,
    Settings(Option<super::settings::Section>),
}

/// The page showing: the last page gone to, or else the page of menu place
/// `place`. A place past the end — the libraries changed under it — is
/// Home.
pub(crate) fn page<'a>(libraries: &'a [Library], place: usize, top: Option<&'a Route>) -> Page<'a> {
    match top {
        Some(Route::Item { id, title }) => Page::Item { id, title },
        Some(Route::Search) => Page::Search,
        Some(Route::Settings(section)) => Page::Settings(*section),
        // The settings, at Servers; the shell finds which server.
        Some(Route::Server(_)) => Page::Settings(Some(super::settings::Section::Servers)),
        // Needs the libraries that are left out too: the shell looks it up.
        Some(Route::Library(_)) => Page::Home,
        None => place
            .checked_sub(1)
            .and_then(|index| libraries.get(index))
            .map_or(Page::Home, Page::Library),
    }
}

/// Where the current place is after the libraries change: on the same
/// library if it is still there, otherwise Home.
pub(crate) fn keep_place(before: &[Library], after: &[Library], place: usize) -> usize {
    let Some(id) = place
        .checked_sub(1)
        .and_then(|index| before.get(index))
        .map(|library| &library.id)
    else {
        return 0;
    };
    after
        .iter()
        .position(|library| &library.id == id)
        .map_or(0, |index| index + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_and_forward_go_through_tabs_and_pages_as_a_browser_does() {
        let at = |place: usize, pages: usize| Location {
            place,
            stack: vec![Route::Search; pages],
            card: None,
        };
        let mut history = History::default();
        // Home → Films → a page on Films.
        history.left(at(0, 0));
        history.left(at(1, 0));
        let here = at(1, 1);
        let here = history.back(here).unwrap_or_default();
        assert_eq!(here, at(1, 0));
        let here = history.back(here).unwrap_or_default();
        assert_eq!(here, at(0, 0), "back across the tab");
        assert!(!history.can_go_back());
        let here = history.forward(here).unwrap_or_default();
        assert_eq!(here, at(1, 0));
        // Somewhere new: the way forward is forgotten.
        history.left(here);
        assert!(!history.can_go_forward());
    }

    fn library(id: &str, kind: Kind) -> Library {
        Library {
            id: id.to_owned(),
            name: id.to_owned(),
            kind,
            image_tag: None,
            posters: Vec::new(),
        }
    }

    /// Jellyfin's own collage is dropped for Koi's cover; a picture someone
    /// chose stays. The cover takes the first few items with a poster.
    #[test]
    fn a_library_keeps_only_a_cover_of_its_own() {
        let item = |id: &str, tag: Option<&str>| -> BaseItemDto {
            let tags = tag.map_or(
                serde_json::json!({}),
                |tag| serde_json::json!({ "Primary": tag }),
            );
            serde_json::from_value(serde_json::json!({ "Id": id, "ImageTags": tags }))
                .expect("an item")
        };
        let items = [
            item("a", Some("ta")),
            item("none", None),
            item("b", Some("tb")),
            item("c", Some("tc")),
            item("d", Some("td")),
            item("e", Some("te")),
            item("f", Some("tf")),
        ];
        let mut library = library("films", Kind::Movies);
        library.image_tag = Some("collage".to_owned());

        let drawn = library.clone().with_cover(false, &items);
        assert_eq!(drawn.image_tag, None);
        let ids: Vec<&str> = drawn.posters.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c", "d", "e"]);
        assert_eq!(
            library.clone().with_cover(true, &[]).image_tag.as_deref(),
            Some("collage")
        );
        // With no posters to draw from, Jellyfin's collage stays.
        assert_eq!(
            library.with_cover(false, &[]).image_tag.as_deref(),
            Some("collage")
        );
    }

    #[test]
    fn a_place_is_a_page_and_stays_on_its_library_when_the_list_changes() {
        let before = [library("films", Kind::Movies), library("tv", Kind::Shows)];
        assert_eq!(page(&before, 0, None), Page::Home);
        assert_eq!(page(&before, 2, None), Page::Library(&before[1]));
        let playback = Route::Settings(Some(crate::shell::settings::Section::Playback));
        assert_eq!(
            page(&before, 2, Some(&playback)),
            Page::Settings(Some(crate::shell::settings::Section::Playback))
        );
        let dune = Route::Item {
            id: "dune".to_owned(),
            title: "Dune".to_owned(),
        };
        assert_eq!(
            page(&before, 2, Some(&dune)),
            Page::Item {
                id: "dune",
                title: "Dune"
            }
        );
        assert_eq!(page(&before, 9, None), Page::Home, "past the end");

        let after = [library("tv", Kind::Shows), library("music", Kind::Music)];
        assert_eq!(keep_place(&before, &after, 2), 1, "tv moved up");
        assert_eq!(keep_place(&before, &after, 1), 0, "films is gone: Home");
        assert_eq!(keep_place(&before, &after, 0), 0);
    }
}
