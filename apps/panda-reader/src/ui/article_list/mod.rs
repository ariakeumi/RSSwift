//! Article search, pagination, and list presentation.

mod actions;
mod macos;
mod motion;
mod navigation;
mod scroll;
mod state;
mod view;
mod visibility;

pub(in crate::ui) use state::{ArticleList, ArticleListEvent};
