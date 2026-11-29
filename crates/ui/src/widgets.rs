//! The drawing underneath the components: the Liquid Glass shader and its
//! shared backdrop (`glass`, ADR-0005, ADR-0010), continuous corners
//! (`shapes`) and the icon font (`icon`). Screens don't use these directly:
//! they go through `ui::material` and `ui::components` (docs/15).

pub mod glass;
pub mod icon;
pub mod shapes;
