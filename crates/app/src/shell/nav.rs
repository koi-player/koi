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
    pub(crate) image_tag: Option<String>,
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
                })
            })
            .collect()
    }
}

/// The name of the first place, and of the sidebar's heading over the
/// libraries.
pub(crate) const HOME: &str = "Home";
pub(crate) const LIBRARIES: &str = "Libraries";

/// The menu's entries: Home, then the libraries under their heading (no
/// heading when there are none). Place 0 is Home; place `n` is library
/// `n - 1`.
pub(crate) fn entries(libraries: &[Library]) -> Vec<SidebarEntry<'_>> {
    let mut entries = Vec::with_capacity(libraries.len() + 2);
    entries.push(SidebarEntry::Item {
        icon: lucide::HOUSE,
        label: HOME,
    });
    if !libraries.is_empty() {
        entries.push(SidebarEntry::Header(LIBRARIES));
    }
    entries.extend(libraries.iter().map(|library| SidebarEntry::Item {
        icon: library.kind.icon(),
        label: library.name.as_str(),
    }));
    entries
}

/// Where the user is: a place in the menu (0 is Home, `n` library `n - 1`)
/// and the pages gone to on top of its page, the last one showing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Location {
    pub(crate) place: usize,
    pub(crate) stack: Vec<Route>,
}

/// How many steps back are kept.
const HISTORY: usize = 100;

/// The way back and the way forward, as a browser keeps them: going
/// somewhere new puts where the user was on the way back and forgets the
/// way forward; going back puts it on the way forward. Every move counts —
/// a tab chosen, a page opened (owner, 2026-11-26).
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
    Item {
        id: String,
        title: String,
    },
    /// The search page (features/0013) — the shell draws it itself.
    Search,
    Settings,
}

/// The page the shell shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Page<'a> {
    Home,
    Library(&'a Library),
    Item { id: &'a str, title: &'a str },
    Search,
    Settings,
}

/// The page showing: the last page gone to, or else the page of menu place
/// `place`. A place past the end — the libraries changed under it — is
/// Home.
pub(crate) fn page<'a>(libraries: &'a [Library], place: usize, top: Option<&'a Route>) -> Page<'a> {
    match top {
        Some(Route::Item { id, title }) => Page::Item { id, title },
        Some(Route::Search) => Page::Search,
        Some(Route::Settings) => Page::Settings,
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
            stack: vec![Route::Settings; pages],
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

    fn view(id: &str, name: &str, kind: Option<&str>) -> BaseItemDto {
        serde_json::from_value(serde_json::json!({
            "Id": id, "Name": name, "CollectionType": kind,
        }))
        .unwrap_or_else(|error| panic!("a view: {error}"))
    }

    fn library(id: &str, kind: Kind) -> Library {
        Library {
            id: id.to_owned(),
            name: id.to_owned(),
            kind,
            image_tag: None,
        }
    }

    #[test]
    fn the_servers_views_become_libraries_in_order_with_their_kind() {
        let views = [
            view("a", "Films", Some("movies")),
            view("b", "Series", Some("tvshows")),
            view("", "No id", Some("music")),
            view("c", "  ", Some("music")),
            view("d", "Mixed", None),
            view("e", "Odd", Some("somethingnew")),
        ];
        let libraries = Library::from_views(&views);
        let found: Vec<(&str, Kind)> = libraries
            .iter()
            .map(|library| (library.name.as_str(), library.kind))
            .collect();
        assert_eq!(
            found,
            [
                ("Films", Kind::Movies),
                ("Series", Kind::Shows),
                ("Mixed", Kind::Folder),
                ("Odd", Kind::Folder),
            ]
        );
    }

    #[test]
    fn the_menu_is_home_then_the_libraries_under_a_heading() {
        let libraries = [library("films", Kind::Movies), library("tv", Kind::Shows)];
        let entries = entries(&libraries);
        assert_eq!(
            entries,
            [
                SidebarEntry::Item {
                    icon: lucide::HOUSE,
                    label: HOME
                },
                SidebarEntry::Header(LIBRARIES),
                SidebarEntry::Item {
                    icon: lucide::FILM,
                    label: "films"
                },
                SidebarEntry::Item {
                    icon: lucide::TV,
                    label: "tv"
                },
            ]
        );
        assert_eq!(super::entries(&[]).len(), 1, "no heading over nothing");
    }

    #[test]
    fn a_place_is_a_page_and_stays_on_its_library_when_the_list_changes() {
        let before = [library("films", Kind::Movies), library("tv", Kind::Shows)];
        assert_eq!(page(&before, 0, None), Page::Home);
        assert_eq!(page(&before, 2, None), Page::Library(&before[1]));
        assert_eq!(page(&before, 2, Some(&Route::Settings)), Page::Settings);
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
