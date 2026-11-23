//! The shared components (ADR-0009). One file each; every one has an entry
//! in the dev gallery, and is not done until it does.

pub(crate) mod badge;
pub(crate) mod button;
pub(crate) mod checkbox;
pub(crate) mod icon_button;
pub(crate) mod menu;
pub(crate) mod progress;
pub(crate) mod radio;
pub(crate) mod segmented;
pub(crate) mod select;
pub(crate) mod slider;
pub(crate) mod surface;
pub(crate) mod text_field;
pub(crate) mod toggle;

pub(crate) use badge::Badge;
pub(crate) use button::{Button, Kind as ButtonKind};
pub(crate) use checkbox::Checkbox;
pub(crate) use icon_button::IconButton;
pub(crate) use menu::Menu;
pub(crate) use progress::Progress;
pub(crate) use radio::Radio;
pub(crate) use segmented::Segmented;
pub(crate) use select::Select;
pub(crate) use slider::Slider;
pub(crate) use surface::Surface;
pub(crate) use text_field::TextField;
pub(crate) use toggle::Toggle;
