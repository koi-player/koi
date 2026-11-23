//! The shared components (ADR-0009). One file each; every one has an entry
//! in the dev gallery, and is not done until it does.

pub(crate) mod button;
pub(crate) mod icon_button;
pub(crate) mod segmented;
pub(crate) mod slider;
pub(crate) mod surface;
pub(crate) mod text_field;
pub(crate) mod toggle;

pub(crate) use button::{Button, Kind as ButtonKind};
pub(crate) use icon_button::IconButton;
pub(crate) use segmented::Segmented;
pub(crate) use slider::Slider;
pub(crate) use surface::Surface;
pub(crate) use text_field::TextField;
pub(crate) use toggle::Toggle;
