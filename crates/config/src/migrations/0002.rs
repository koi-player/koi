//! 0002: the player's ratings have no switch of their own any more: one
//! list of sites decides what shows everywhere, the player included.

use super::Operation;
use crate::Kind;

pub(super) struct Migration;

impl super::Migration for Migration {
    fn operations(&self) -> Vec<Operation> {
        vec![Operation::Remove {
            file: Kind::Config,
            key: "playback.show_rating",
        }]
    }
}
