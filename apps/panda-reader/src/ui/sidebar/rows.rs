use panda_core::{Feed, Scope};
use std::collections::HashSet;

pub(super) fn expand_folders_with_new_feeds(
    collapsed_folders: &mut Vec<String>,
    previous_feeds: &[Feed],
    feeds: &[Feed],
) -> bool {
    if collapsed_folders.is_empty() {
        return false;
    }
    let previous_ids: HashSet<_> = previous_feeds.iter().map(|feed| feed.id).collect();
    let folders_with_new_feeds: HashSet<_> = feeds
        .iter()
        .filter(|feed| !previous_ids.contains(&feed.id))
        .filter_map(|feed| feed.folder.as_deref())
        .filter(|folder| !folder.is_empty())
        .collect();
    let previous_count = collapsed_folders.len();
    collapsed_folders.retain(|folder| !folders_with_new_feeds.contains(folder.as_str()));
    collapsed_folders.len() != previous_count
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum SidebarRow {
    Feed {
        feed_index: usize,
        has_error: bool,
    },
    Folder {
        name: String,
        unread: i64,
        collapsed: bool,
    },
}

/// Resolve a zero-based subscription position in the displayed sidebar order.
pub(super) fn sidebar_feed_at(
    all_feeds: &[Feed],
    folder_order: &[String],
    collapsed_folders: &[String],
    unread_only: bool,
    index: usize,
) -> Option<i64> {
    sidebar_rows(all_feeds, folder_order, collapsed_folders, unread_only)
        .into_iter()
        .filter_map(|row| match row {
            SidebarRow::Feed { feed_index, .. } => Some(all_feeds[feed_index].id),
            SidebarRow::Folder { .. } => None,
        })
        .nth(index)
}

/// Cycle through visible subscriptions, preserving the unread filter.
pub(crate) fn cycle_subscription_scope(
    all_feeds: &[Feed],
    folder_order: &[String],
    collapsed_folders: &[String],
    scope: &Scope,
    backwards: bool,
) -> Option<Scope> {
    let ids = sidebar_rows(
        all_feeds,
        folder_order,
        collapsed_folders,
        scope.is_unread(),
    )
    .into_iter()
    .filter_map(|row| match row {
        SidebarRow::Feed { feed_index, .. } => Some(all_feeds[feed_index].id),
        SidebarRow::Folder { .. } => None,
    })
    .collect::<Vec<_>>();
    if ids.is_empty() {
        return None;
    }
    let current = match scope {
        Scope::Feed(id) | Scope::UnreadFeed(id) => ids.iter().position(|value| value == id),
        _ => None,
    };
    let next = match (current, backwards) {
        (Some(index), true) => (index + ids.len() - 1) % ids.len(),
        (Some(index), false) => (index + 1) % ids.len(),
        (None, true) => ids.len() - 1,
        (None, false) => 0,
    };
    Some(Scope::Feed(ids[next]).with_unread_only(scope.is_unread()))
}

/// Keep the exhausted feed as the anchor even after the unread filter hides it.
pub(crate) fn next_subscription_scope(
    all_feeds: &[Feed],
    folder_order: &[String],
    collapsed_folders: &[String],
    scope: &Scope,
) -> Option<Scope> {
    let current = match scope {
        Scope::Feed(id) | Scope::UnreadFeed(id) => *id,
        _ => return None,
    };
    let mut feeds = sidebar_rows(all_feeds, folder_order, &[], false)
        .into_iter()
        .filter_map(|row| match row {
            SidebarRow::Feed { feed_index, .. } => Some(&all_feeds[feed_index]),
            SidebarRow::Folder { .. } => None,
        });
    feeds.find(|feed| feed.id == current)?;
    let next = feeds.find(|feed| {
        (!scope.is_unread() || feed.unread > 0)
            && !feed
                .folder
                .as_ref()
                .is_some_and(|folder| !folder.is_empty() && collapsed_folders.contains(folder))
    })?;
    Some(Scope::Feed(next.id).with_unread_only(scope.is_unread()))
}

/// Build visible rows without discarding feeds from the subscription library.
pub(super) fn sidebar_rows(
    all_feeds: &[Feed],
    folder_order: &[String],
    collapsed_folders: &[String],
    unread_only: bool,
) -> Vec<SidebarRow> {
    let mut folders: std::collections::HashMap<String, Vec<usize>> =
        std::collections::HashMap::new();
    for (index, feed) in all_feeds.iter().enumerate() {
        if unread_only && feed.unread <= 0 {
            continue;
        }
        folders
            .entry(feed.folder.clone().unwrap_or_default())
            .or_default()
            .push(index);
    }
    for feeds in folders.values_mut() {
        feeds.sort_by_cached_key(|index| all_feeds[*index].title.to_lowercase());
    }
    let mut folder_names = folders
        .keys()
        .filter(|name| !name.is_empty())
        .cloned()
        .collect::<Vec<_>>();
    folder_names.sort_by_key(|name| name.to_lowercase());
    let mut folder_order = folder_order
        .iter()
        .filter(|name| folder_names.iter().any(|folder| folder == *name))
        .cloned()
        .collect::<Vec<_>>();
    for name in &folder_names {
        if !folder_order.iter().any(|existing| existing == name) {
            folder_order.push(name.clone());
        }
    }

    let mut rows = Vec::with_capacity(all_feeds.len() + folder_order.len());
    if let Some(root_feeds) = folders.remove("") {
        rows.extend(root_feeds.into_iter().map(|feed_index| SidebarRow::Feed {
            feed_index,
            has_error: all_feeds[feed_index].last_error.is_some(),
        }));
    }
    for folder in folder_order {
        let Some(feeds) = folders.remove(&folder) else {
            continue;
        };
        let collapsed = collapsed_folders.iter().any(|name| name == &folder);
        let unread = feeds.iter().map(|index| all_feeds[*index].unread).sum();
        rows.push(SidebarRow::Folder {
            name: folder,
            unread,
            collapsed,
        });
        if !collapsed {
            rows.extend(feeds.into_iter().map(|feed_index| SidebarRow::Feed {
                feed_index,
                has_error: all_feeds[feed_index].last_error.is_some(),
            }));
        }
    }
    rows
}
