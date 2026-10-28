#[path = "../src/app/window_chrome.rs"]
#[allow(dead_code)]
mod window_chrome;

use window_chrome::*;

#[test]
fn tiling_on_laptop_and_desktop_leaves_a_readable_article_pane() {
    // Half-width and quarter-screen tiles on common logical display sizes.
    for (screen_width, screen_height) in [(1440., 900.), (1920., 1080.)] {
        let width = screen_width / 2.;
        let height = screen_height / 2.;
        assert!(MAC_MIN_WIDTH <= width);
        assert!(MAC_MIN_HEIGHT <= height);
        let layout = mac_column_layout(width, false);
        assert!(layout.sidebar_collapsed);
        assert!(!layout.sidebar_available);
        assert!(layout.reader_width >= 320.);
        assert_eq!(layout.reader_width + layout.list_width, width);
    }
}

#[test]
fn filling_the_desktop_restores_the_sidebar_unless_explicitly_hidden() {
    let full = mac_column_layout(1320., false);
    assert!(!full.sidebar_collapsed);
    assert!(full.sidebar_available);
    assert_eq!(full.list_width + full.reader_width + 225., 1320.);
    let hidden = mac_column_layout(1320., true);
    assert!(hidden.sidebar_collapsed);
    assert_eq!(hidden.reader_width, full.reader_width + 225.);
}

#[test]
fn minimum_window_size_keeps_both_reading_panes_usable() {
    let layout = mac_column_layout(MAC_MIN_WIDTH, false);
    assert!(layout.list_width >= 280.);
    assert!(layout.reader_width >= 320.);
}
