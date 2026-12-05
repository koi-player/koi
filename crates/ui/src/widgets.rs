//! The drawing underneath the components: the Liquid Glass (`glass`, the
//! `koi-glass` crate), continuous corners (`shapes`) and the icon font
//! (`icon`). Screens don't use these directly: they go through
//! `ui::material` and `ui::components`.

pub use koi_glass as glass;
pub mod icon;
pub mod shapes;
