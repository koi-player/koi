//! Reusable JellyRS widgets — the design-system component layer (docs/15 §15.8).
//!
//! Custom-painted egui widgets carrying the brand look and the jelly motion
//! (spec: `design/components/**/*.prompt.md`). They live in `app` during M1;
//! promote to a `jellyrs-ui` crate as the set grows (features/0002, docs/02 §2.2).
#![allow(
    dead_code,
    reason = "widget-library foundation: the full variant/size API is consumed by \
              the screens as they land (features/0002)."
)]

mod button;
pub(crate) mod icon;
mod input;

// `ButtonVariant` is re-exported once a screen selects it explicitly.
pub(crate) use button::{Button, ButtonSize};
pub(crate) use input::Input;
