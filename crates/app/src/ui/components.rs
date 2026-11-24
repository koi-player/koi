//! The shared components (ADR-0009). One file each; every one has an entry
//! in the dev gallery, and is not done until it does.

pub(crate) mod badge;
pub(crate) mod button;
pub(crate) mod checkbox;
pub(crate) mod dialog;
pub(crate) mod icon_button;
pub(crate) mod list_row;
pub(crate) mod menu;
pub(crate) mod popover;
pub(crate) mod progress;
pub(crate) mod radio;
pub(crate) mod search_field;
pub(crate) mod segmented;
pub(crate) mod select;
pub(crate) mod sidebar;
pub(crate) mod slider;
pub(crate) mod surface;
pub(crate) mod tab_bar;
pub(crate) mod text_field;
pub(crate) mod toggle;
pub(crate) mod toolbar;
pub(crate) mod tooltip;

pub(crate) use crate::ui::popup::Item as MenuItem;
pub(crate) use badge::Badge;
pub(crate) use button::{Button, Kind as ButtonKind};
pub(crate) use checkbox::Checkbox;
pub(crate) use dialog::Dialog;
pub(crate) use icon_button::IconButton;
pub(crate) use list_row::ListRow;
pub(crate) use menu::Menu;
pub(crate) use popover::Popover;
pub(crate) use progress::Progress;
pub(crate) use radio::Radio;
pub(crate) use search_field::SearchField;
pub(crate) use segmented::Segmented;
pub(crate) use select::Select;
pub(crate) use sidebar::{Sidebar, SidebarEntry};
pub(crate) use slider::Slider;
pub(crate) use surface::Surface;
pub(crate) use tab_bar::TabBar;
pub(crate) use text_field::TextField;
pub(crate) use toggle::Toggle;
pub(crate) use toolbar::Toolbar;
pub(crate) use tooltip::Tooltip;
