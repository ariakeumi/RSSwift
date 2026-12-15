---
title: Architecture boundaries
description: Where application orchestration, persistent data, network work, and temporary UI state belong.
---

Panda Reader keeps the database as the authority for saved library state. The UI holds temporary state such as focus, scroll position, open panels, and request epochs. Service commands capture their workspace when queued, and database writes check that the target article belongs to that workspace.

## Main boundaries

| Area | Owns |
| --- | --- |
| `panda-core` | Shared article, feed, workspace, and translation types |
| `panda-store` | SQLite schema, queries, transactions, FTS, and persisted caches |
| `panda-providers` | Miniflux and FreshRSS protocol clients and provider settings |
| `panda-content` / `panda-plugins` | Host-owned article processing and plugin execution |
| `panda-translate` | Translation providers, segmentation, and translation settings |
| `apps/panda-reader/src/services` | Network orchestration, task routing, persistence calls, and cancellation |
| `apps/panda-reader/src/ui` | GPUI state and rendering on Windows and Linux |
| `apps/panda-reader/macos` | SwiftUI scenes, state, settings, and the TextKit 2 article view on macOS |

The store is split by concern under `crates/panda-store/src/store/`. HTTP retrieval for local RSS feeds and article pages lives in the application service layer. The store receives fetched input, prepares parsed feed data, and persists it. SQLite remains a single-writer database with WAL and independent read connections.

## Background work

`services/task_coordinator.rs` owns bounded general, synchronization, and title-translation lanes. Network-bound synchronization runs outside the general reader lane. Provider mark flushes are coalesced by workspace; translations share matching in-flight work; changing or closing an article cancels its article tasks. Store updates for extraction use a source revision check so a fetch started against old content cannot overwrite a newer article.

Use the existing task identities and cancellation path for background work. Keep the UI thread available while requests run.

## UI state

On macOS, Cargo compiles and links the SwiftUI app using Xcode. The Swift bridge calls into Rust on background threads and includes the library source with each request. `ReaderModel` tracks the current query and article so results from previous selections can be discarded. Rust converts prepared article HTML to styled blocks. AppKit displays them in a TextKit 2 text view and requests images through the Rust network service.

In the GPUI app, `ReaderWindow` composes state structs for the article list, reader, settings, sidebar, editor, and status bar. Both frontends use the same preferences, services, and store. Keep temporary UI state out of the database and check that a service response still applies to the current view before displaying it.

Extract a subtree into its own GPUI entity when it needs an independent update lifecycle or measured rendering work shows that parent updates are costly. Simple views can remain state plus render methods; do not create an entity per control.

## Validation

- Automated formatting, workspace tests, Clippy, and native build checks run in GitHub Actions.
- Use the [GUI smoke test](./gui-smoke-test/) for desktop behavior CI cannot exercise, including IME composition, platform shortcuts, and X11/Wayland rendering.
