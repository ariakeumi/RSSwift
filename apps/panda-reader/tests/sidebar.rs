#[path = "../src/ui/sidebar/rows.rs"]
mod rows;

use panda_core::{Feed, Scope};
use rows::next_subscription_scope;
use rows::{SidebarRow, expand_folders_with_new_feeds, sidebar_feed_at, sidebar_rows};

fn feed(id: i64, folder: Option<&str>, unread: i64) -> Feed {
    Feed {
        id,
        title: format!("Feed {id}"),
        feed_url: format!("https://example.com/{id}"),
        site_url: None,
        folder: folder.map(str::to_owned),
        unread,
        last_error: None,
        auto_translate_titles: false,
        auto_extract_full_text: None,
        auto_translate: false,
    }
}

#[test]
fn new_subscriptions_open_their_folder_once() {
    let previous = vec![feed(1, Some("News"), 0), feed(2, Some("Tech"), 0)];
    let feeds = vec![
        feed(1, Some("News"), 3),
        feed(2, Some("Tech"), 0),
        feed(3, Some("Tech"), 1),
        feed(4, None, 0),
    ];
    let mut collapsed = vec!["News".into(), "Tech".into()];

    assert!(expand_folders_with_new_feeds(
        &mut collapsed,
        &previous,
        &feeds
    ));
    assert_eq!(collapsed, ["News"]);
    assert_eq!(sidebar_feed_at(&feeds, &[], &collapsed, true, 0), Some(3));

    collapsed.push("Tech".into());
    assert!(!expand_folders_with_new_feeds(
        &mut collapsed,
        &feeds,
        &feeds
    ));
    assert_eq!(collapsed, ["News", "Tech"]);
}

#[test]
fn unread_hides_read_feeds_and_empty_folders_then_updates_with_counts() {
    let mut feeds = vec![
        feed(1, None, 0),
        feed(2, None, 1),
        feed(3, Some("Empty"), 0),
        feed(4, Some("News"), 2),
        feed(5, Some("News"), 0),
    ];
    assert_eq!(
        sidebar_rows(&feeds, &[], &[], true),
        vec![
            SidebarRow::Feed {
                feed_index: 1,
                has_error: false
            },
            SidebarRow::Folder {
                name: "News".into(),
                unread: 2,
                collapsed: false
            },
            SidebarRow::Feed {
                feed_index: 3,
                has_error: false
            },
        ]
    );
    feeds[1].unread = 0;
    feeds[3].unread = 0;
    assert!(sidebar_rows(&feeds, &[], &[], true).is_empty());
    feeds[0].unread = 1;
    assert_eq!(sidebar_rows(&feeds, &[], &[], true).len(), 1);
    // Switching to All/Starred restores every feed and folder.
    assert_eq!(sidebar_rows(&feeds, &[], &[], false).len(), 7);
}

#[test]
fn unread_preserves_folder_order_collapse_and_feed_errors() {
    let mut feeds = vec![feed(1, Some("Alpha"), 1), feed(2, Some("Zulu"), 2)];
    feeds[0].last_error = Some("offline".into());
    assert_eq!(
        sidebar_rows(
            &feeds,
            &["Zulu".into(), "Alpha".into()],
            &["Zulu".into()],
            true
        ),
        vec![
            SidebarRow::Folder {
                name: "Zulu".into(),
                unread: 2,
                collapsed: true
            },
            SidebarRow::Folder {
                name: "Alpha".into(),
                unread: 1,
                collapsed: false
            },
            SidebarRow::Feed {
                feed_index: 0,
                has_error: true
            },
        ]
    );
}

#[test]
fn feed_and_folder_navigation_preserves_unread_until_a_library_shortcut_is_selected() {
    let scope = Scope::Feed(1).with_unread_only(Scope::Unread.is_unread());
    assert_eq!(scope, Scope::UnreadFeed(1));
    let scope = Scope::Folder("News".into()).with_unread_only(scope.is_unread());
    assert_eq!(scope, Scope::UnreadFolder("News".into()));
    for shortcut in [Scope::All, Scope::Starred, Scope::Later] {
        assert_eq!(
            shortcut.clone().with_unread_only(scope.is_unread()),
            shortcut
        );
    }
    assert_eq!(Scope::Feed(1).with_unread_only(false), Scope::Feed(1));
}

#[test]
fn subscription_positions_follow_visible_feed_order_and_ignore_folder_headers() {
    let feeds = vec![
        feed(5, Some("Alpha"), 1),
        feed(2, None, 0),
        feed(4, Some("Zulu"), 2),
        feed(1, None, 1),
        feed(3, Some("Zulu"), 0),
    ];
    let order = vec!["Zulu".into(), "Alpha".into()];
    let visible_ids = |collapsed: &[String], unread| {
        (0..6)
            .filter_map(|index| sidebar_feed_at(&feeds, &order, collapsed, unread, index))
            .collect::<Vec<_>>()
    };
    assert_eq!(visible_ids(&[], false), vec![1, 2, 3, 4, 5]);
    assert_eq!(visible_ids(&["Zulu".into()], false), vec![1, 2, 5]);
    assert_eq!(visible_ids(&[], true), vec![1, 4, 5]);
    assert_eq!(visible_ids(&["Zulu".into()], true), vec![1, 5]);
    assert_eq!(sidebar_feed_at(&feeds, &order, &[], false, 5), None);
    assert_eq!(sidebar_feed_at(&[], &[], &[], false, 0), None);
}

#[test]
fn next_subscription_uses_sidebar_order_and_stops_at_the_end() {
    let feeds = vec![
        feed(5, Some("Alpha"), 1),
        feed(2, None, 0),
        feed(4, Some("Zulu"), 2),
        feed(1, None, 0),
        feed(3, Some("Zulu"), 0),
    ];
    let order = vec!["Zulu".into(), "Alpha".into()];
    for (current, expected) in [
        (1, Some(2)),
        (2, Some(3)),
        (3, Some(4)),
        (4, Some(5)),
        (5, None),
    ] {
        assert_eq!(
            next_subscription_scope(&feeds, &order, &[], &Scope::Feed(current)),
            expected.map(Scope::Feed)
        );
    }
    assert_eq!(
        next_subscription_scope(&feeds, &order, &["Zulu".into()], &Scope::Feed(2)),
        Some(Scope::Feed(5))
    );
    // Even a selected feed inside a newly collapsed folder keeps its position.
    assert_eq!(
        next_subscription_scope(&feeds, &order, &["Zulu".into()], &Scope::Feed(3)),
        Some(Scope::Feed(5))
    );
    assert_eq!(
        next_subscription_scope(&feeds, &order, &[], &Scope::Feed(99)),
        None
    );
    for scope in [
        Scope::All,
        Scope::Unread,
        Scope::Starred,
        Scope::Later,
        Scope::Folder("Zulu".into()),
    ] {
        assert_eq!(next_subscription_scope(&feeds, &order, &[], &scope), None);
    }
}

#[test]
fn next_unread_subscription_keeps_hidden_current_feed_as_its_anchor() {
    let feeds = vec![
        feed(1, None, 0),
        feed(2, None, 0),
        feed(3, None, 2),
        feed(4, None, 0),
    ];
    assert_eq!(
        next_subscription_scope(&feeds, &[], &[], &Scope::UnreadFeed(1)),
        Some(Scope::UnreadFeed(3))
    );
    assert_eq!(
        next_subscription_scope(&feeds, &[], &[], &Scope::UnreadFeed(3)),
        None
    );
    assert_eq!(
        next_subscription_scope(&[], &[], &[], &Scope::UnreadFeed(1)),
        None
    );
}

#[test]
fn subscription_cycle_follows_visible_order_wraps_and_preserves_unread() {
    use rows::cycle_subscription_scope as cycle;
    let feeds = vec![
        feed(1, None, 0),
        feed(2, Some("Alpha"), 1),
        feed(3, Some("Zulu"), 2),
        feed(4, Some("Zulu"), 0),
        feed(5, Some("Hidden"), 3),
    ];
    let order = vec!["Zulu".into(), "Alpha".into(), "Hidden".into()];
    let collapsed = vec!["Hidden".into()];
    let visible = [1, 3, 4, 2];
    for (index, id) in visible.iter().enumerate() {
        assert_eq!(
            cycle(&feeds, &order, &collapsed, &Scope::Feed(*id), false),
            Some(Scope::Feed(visible[(index + 1) % visible.len()]))
        );
        assert_eq!(
            cycle(&feeds, &order, &collapsed, &Scope::Feed(*id), true),
            Some(Scope::Feed(
                visible[(index + visible.len() - 1) % visible.len()]
            ))
        );
    }
    assert_eq!(
        cycle(&feeds, &order, &collapsed, &Scope::UnreadFeed(3), false),
        Some(Scope::UnreadFeed(2))
    );
    assert_eq!(
        cycle(&feeds, &order, &collapsed, &Scope::UnreadFeed(3), true),
        Some(Scope::UnreadFeed(2))
    );
    assert_eq!(
        cycle(&feeds, &order, &collapsed, &Scope::All, false),
        Some(Scope::Feed(1))
    );
    assert_eq!(
        cycle(&feeds, &order, &collapsed, &Scope::All, true),
        Some(Scope::Feed(2))
    );
    assert_eq!(
        cycle(&feeds, &order, &collapsed, &Scope::Unread, false),
        Some(Scope::UnreadFeed(3))
    );
    assert_eq!(
        cycle(&feeds, &order, &collapsed, &Scope::Feed(5), false),
        Some(Scope::Feed(1))
    );
    assert_eq!(cycle(&[], &[], &[], &Scope::All, false), None);
    assert_eq!(cycle(&feeds[..1], &[], &[], &Scope::Unread, true), None);
    assert_eq!(
        cycle(&feeds[..1], &[], &[], &Scope::Feed(1), true),
        Some(Scope::Feed(1))
    );
}
