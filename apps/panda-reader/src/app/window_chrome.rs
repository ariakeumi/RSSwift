//! Geometry shared by AppKit window controls and the macOS reading panes.

pub(crate) const MAC_TOOLBAR_HEIGHT: f32 = 52.;
pub(crate) const SIDEBAR_WIDTH: f32 = 225.;
pub(crate) const MAC_TRAFFIC_LIGHT_LEADING: f32 = 20.;
pub(crate) const MAC_TRAFFIC_LIGHT_RESERVED: f32 = 104.;
pub(crate) const MAC_SIDEBAR_BREAKPOINT: f32 = 1040.;
pub(crate) const MAC_MIN_WIDTH: f32 = 600.;
pub(crate) const MAC_MIN_HEIGHT: f32 = 360.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MacColumnLayout {
    pub sidebar_collapsed: bool,
    pub sidebar_available: bool,
    pub list_width: f32,
    pub reader_width: f32,
}

pub(crate) fn mac_column_layout(width: f32, sidebar_collapsed: bool) -> MacColumnLayout {
    let sidebar_available = width >= MAC_SIDEBAR_BREAKPOINT;
    let sidebar_collapsed = sidebar_collapsed || !sidebar_available;
    let list_width = if width < 800. { 280. } else { 320. };
    MacColumnLayout {
        sidebar_collapsed,
        sidebar_available,
        list_width,
        reader_width: width - list_width - if sidebar_collapsed { 0. } else { SIDEBAR_WIDTH },
    }
}
