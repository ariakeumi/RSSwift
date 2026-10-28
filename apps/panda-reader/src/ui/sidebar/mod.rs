//! Feed navigation and folder presentation.

mod actions;
mod rows;
mod state;
mod view;

pub(in crate::ui) use rows::next_subscription_scope;
pub(in crate::ui) use state::{Sidebar, SidebarEvent};
