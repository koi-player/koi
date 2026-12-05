//! The drawing underneath the components: the Liquid Glass shader and its
//! shared backdrop (`glass`), continuous corners (`shapes`) and the icon
//! font (`icon`). Screens don't use these directly: they go through
//! `ui::material` and `ui::components`.

pub mod glass;
pub mod icon;
pub mod shapes;
