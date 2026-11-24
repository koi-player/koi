//! What a drop-down list is made of: rows, and the lines between groups of
//! them.

use crate::ui::tokens::menu;

/// One row of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Row<'a> {
    pub(super) label: &'a str,
    pub(super) icon: Option<char>,
    pub(super) shortcut: Option<&'a str>,
    pub(super) enabled: bool,
    pub(super) destructive: bool,
}

/// One thing in a list: a row, or a line between groups of rows.
///
/// ```ignore
/// const MORE: [Item; 4] = [
///     Item::new("Play next").icon(lucide::PLAY),
///     Item::new("Download").icon(lucide::DOWNLOAD).disabled(),
///     Item::Separator,
///     Item::new("Remove").icon(lucide::TRASH_2).destructive(),
/// ];
/// ```
///
/// Apple's rule for icons: every row of a group has one, or none does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Item<'a> {
    Row(Row<'a>),
    Separator,
}

impl<'a> Item<'a> {
    /// A plain row.
    #[must_use]
    pub(crate) const fn new(label: &'a str) -> Self {
        Self::Row(Row {
            label,
            icon: None,
            shortcut: None,
            enabled: true,
            destructive: false,
        })
    }

    /// Gives the row an icon, before its words.
    #[must_use]
    pub(crate) const fn icon(self, icon: char) -> Self {
        match self {
            Self::Row(row) => Self::Row(Row {
                icon: Some(icon),
                ..row
            }),
            Self::Separator => self,
        }
    }

    /// Shows the keys that do the same thing, at the row's end. The list
    /// only shows them: making the keys work is the screen's job.
    #[must_use]
    pub(crate) const fn shortcut(self, shortcut: &'a str) -> Self {
        match self {
            Self::Row(row) => Self::Row(Row {
                shortcut: Some(shortcut),
                ..row
            }),
            Self::Separator => self,
        }
    }

    /// Switches the row off: it is shown dimmed and cannot be chosen.
    #[must_use]
    pub(crate) const fn disabled(self) -> Self {
        match self {
            Self::Row(row) => Self::Row(Row {
                enabled: false,
                ..row
            }),
            Self::Separator => self,
        }
    }

    /// Marks the row as destroying something: it is shown in red. Put it
    /// last, after a separator.
    #[must_use]
    pub(crate) const fn destructive(self) -> Self {
        match self {
            Self::Row(row) => Self::Row(Row {
                destructive: true,
                ..row
            }),
            Self::Separator => self,
        }
    }

    /// The row's words; a separator has none.
    #[must_use]
    pub(crate) fn label(&self) -> Option<&'a str> {
        match self {
            Self::Row(row) => Some(row.label),
            Self::Separator => None,
        }
    }

    /// The row, if this is one that can be chosen.
    pub(super) fn choosable(&self) -> Option<&Row<'a>> {
        match self {
            Self::Row(row) if row.enabled => Some(row),
            _ => None,
        }
    }

    pub(super) fn height(&self) -> f32 {
        match self {
            Self::Row(_) => menu::ROW,
            Self::Separator => menu::SEPARATOR,
        }
    }
}

/// What a list is made from: plain words, or items with their extras.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Rows<'a> {
    Words(&'a [&'a str]),
    Items(&'a [Item<'a>]),
}

impl<'a> Rows<'a> {
    pub(super) fn len(&self) -> usize {
        match self {
            Self::Words(words) => words.len(),
            Self::Items(items) => items.len(),
        }
    }

    pub(super) fn get(&self, index: usize) -> Option<Item<'a>> {
        match self {
            Self::Words(words) => words.get(index).map(|word| Item::new(word)),
            Self::Items(items) => items.get(index).copied(),
        }
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = Item<'a>> + '_ {
        (0..self.len()).filter_map(|index| self.get(index))
    }

    pub(super) fn choosable(&self, index: usize) -> bool {
        self.get(index)
            .is_some_and(|item| item.choosable().is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_keep_what_they_are_given_and_a_separator_takes_nothing() {
        let row = Item::new("Remove").icon('x').shortcut("Del").destructive();
        let Item::Row(remove) = row else {
            panic!("a row");
        };
        assert_eq!(remove.icon, Some('x'));
        assert_eq!(remove.shortcut, Some("Del"));
        assert!(remove.destructive && remove.enabled);
        assert!(row.choosable().is_some());
        assert!(Item::new("x").disabled().choosable().is_none());
        assert_eq!(Item::Separator.icon('x').disabled(), Item::Separator);
        assert!(Item::Separator.height() < Item::new("x").height());
    }
}
