use crate::services::{Command, SyncProgress};
use crate::ui::i18n;
use crate::ui::window::ReaderWindow;
use gpui_kit::*;
use panda_core::Scope;
use panda_providers::{ProviderKind, ProviderSettings};
use std::time::Duration;
use tokio::sync::{oneshot, oneshot::error::TryRecvError, watch};

mod removal;

impl ReaderWindow {
    pub(in crate::ui) fn connect_provider(&mut self, cx: &mut Context<Self>) {
        if self.settings.is_connecting {
            return;
        }
        let Some(kind) = self.settings.library_source.provider() else {
            return;
        };
        let endpoint = self
            .settings
            .provider_url_input
            .read(cx)
            .value()
            .to_string();
        let username = self
            .settings
            .provider_username_input
            .read(cx)
            .value()
            .to_string();
        let secret = self
            .settings
            .provider_secret_input
            .read(cx)
            .value()
            .to_string();
        let (reply, response) = oneshot::channel();
        self.services.send(Command::Connect {
            kind,
            endpoint: endpoint.clone(),
            username: username.clone(),
            secret: secret.clone(),
            reply,
        });
        self.settings.is_connecting = true;
        self.set_busy(self.t("Connecting upstream…"));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = response
                .await
                .unwrap_or_else(|_| Err("Background service stopped".into()));
            let _ = this.update(cx, |this, cx| {
                this.settings.is_connecting = false;
                match result {
                    Ok(outcome) => {
                        this.settings.provider_settings.insert(
                            kind,
                            ProviderSettings {
                                endpoint,
                                username: if kind == ProviderKind::FreshRss {
                                    username
                                } else {
                                    String::new()
                                },
                                secret,
                            },
                        );
                        this.set_flash(
                            i18n::format(
                                this.preferences.language,
                                "Connected: {}",
                                outcome.account_name,
                            ),
                            cx,
                        );
                        this.load_snapshot(cx);
                        this.refresh(cx);
                    }
                    Err(error) => this.set_error(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::ui) fn disconnect_provider(&mut self, cx: &mut Context<Self>) {
        let Some(kind) = self.settings.library_source.provider() else {
            return;
        };
        let (reply, response) = oneshot::channel();
        self.services.send(Command::Disconnect { kind, reply });
        cx.spawn(async move |this, cx| {
            let result = response
                .await
                .unwrap_or_else(|_| Err("Background service stopped".into()));
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.settings.provider_settings.remove(&kind);
                        this.set_flash(
                            this.t("Disconnected; cached articles remain available"),
                            cx,
                        );
                    }
                    Err(error) => this.set_error(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::ui) fn add_feed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let url = self.settings.add_input.read(cx).value().trim().to_string();
        if url.is_empty() {
            return;
        }
        let _ = self
            .settings
            .add_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        let (reply, response) = oneshot::channel();
        self.services.send(Command::AddFeed { url, reply });
        self.set_busy(self.t("Adding feed…"));
        cx.spawn(async move |this, cx| {
            let result = response
                .await
                .unwrap_or_else(|_| Err("Background service stopped".to_string()));
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.set_flash(this.t("Feed added"), cx);
                        this.load_snapshot(cx);
                    }
                    Err(error) => this.set_error(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::ui) fn remove_feed(&mut self, id: i64, cx: &mut Context<Self>) {
        let (reply, response) = oneshot::channel();
        self.services.send(Command::RemoveFeed { id, reply });
        self.set_busy(self.t("Removing feed…"));
        cx.spawn(async move |this, cx| {
            let result = response
                .await
                .unwrap_or_else(|_| Err("Background service stopped".to_string()));
            let _ = this.update(cx, |this, cx| {
                this.sidebar.update(cx, |sidebar, cx| {
                    sidebar.pending_remove_feed = None;
                    cx.notify();
                });
                match result {
                    Ok(()) => {
                        this.update_article_reader(cx, |reader| {
                            reader.request_epoch.next();
                            reader.is_extracting = false;
                            reader.article = None;
                            reader.body_html = SharedString::default();
                            reader.body_markdown = SharedString::default();
                            reader.showing_translation = false;
                        });
                        this.update_article_list(cx, |list, _| list.scope = Scope::All);
                        this.set_flash(this.t("Feed removed from provider and locally"), cx);
                        this.load_snapshot(cx);
                    }
                    Err(error) => this.set_error(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::ui) fn refresh(&mut self, cx: &mut Context<Self>) {
        self.refresh_with_force(false, cx);
    }

    pub(in crate::ui) fn refresh_with_force(&mut self, force: bool, cx: &mut Context<Self>) {
        self.start_refresh(None, force, cx);
    }

    fn start_refresh(&mut self, feed_id: Option<i64>, force: bool, cx: &mut Context<Self>) {
        if self.sidebar.read(cx).is_refreshing {
            return;
        }
        let workspace = self.settings.library_source.workspace().to_owned();
        let (reply, response) = oneshot::channel();
        let (progress, mut updates) = watch::channel(SyncProgress::Starting);
        let command = match feed_id {
            Some(id) => Command::RefreshFeed {
                id,
                progress: Some(progress),
                reply,
            },
            None => Command::Refresh {
                force,
                progress: Some(progress),
                reply,
            },
        };
        self.services.send(command);
        self.sidebar.update(cx, |sidebar, cx| {
            sidebar.is_refreshing = true;
            sidebar.sync_workspace = Some(workspace.clone());
            sidebar.sync_progress = Some(SyncProgress::Starting);
            sidebar.sync_failed = false;
            cx.notify();
        });
        self.set_busy(self.t("Syncing…"));
        let status_token = self.status.token;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let mut response = response;
            let result = loop {
                match response.try_recv() {
                    Ok(result) => break result,
                    Err(TryRecvError::Closed) => {
                        break Err("Background service stopped".to_string());
                    }
                    Err(TryRecvError::Empty) => {}
                }
                let progress = updates.borrow_and_update().clone();
                if this
                    .update(cx, |this, cx| {
                        let progress_changed = this.sidebar.update(cx, |sidebar, cx| {
                            if sidebar.sync_progress.as_ref() != Some(&progress) {
                                sidebar.sync_progress = Some(progress);
                                cx.notify();
                                return true;
                            }
                            false
                        });
                        if progress_changed {
                            cx.notify();
                        }
                        if this.settings.library_source.workspace() != workspace {
                            return;
                        }
                        let should_load = {
                            let list = this.list.read(cx);
                            list.articles.is_empty() && !list.is_loading
                        };
                        if should_load {
                            this.load_snapshot(cx);
                        }
                    })
                    .is_err()
                {
                    return;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
            };
            let _ = this.update(cx, |this, cx| {
                this.sidebar.update(cx, |sidebar, cx| {
                    sidebar.is_refreshing = false;
                    sidebar.sync_progress = None;
                    sidebar.sync_failed = result.is_err();
                    cx.notify();
                });
                if this.settings.library_source.workspace() != workspace {
                    if this.status.token == status_token {
                        this.clear_status();
                    }
                    cx.notify();
                    return;
                }
                match result {
                    Ok(count) => {
                        this.record_refresh_success();
                        let message = if feed_id.is_some() {
                            this.t("Feed refreshed").to_owned()
                        } else {
                            i18n::format(this.preferences.language, "Synced {} articles", count)
                        };
                        this.set_flash(message, cx);
                    }
                    Err(error) => this.set_error(error),
                }
                this.load_snapshot(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::ui) fn import_opml(&mut self, cx: &mut Context<Self>) {
        let weak = cx.entity().downgrade();
        let services = self.services.clone();
        cx.spawn(async move |_, cx| {
            let Some(file) = rfd::AsyncFileDialog::new()
                .add_filter("OPML", &["opml", "xml"])
                .pick_file()
                .await
            else {
                return;
            };
            let content = String::from_utf8_lossy(&file.read().await).into_owned();
            let (reply, response) = oneshot::channel();
            services.send(Command::ImportOpml { content, reply });
            let result = response
                .await
                .unwrap_or_else(|_| Err("Background service stopped".to_string()));
            let _ = weak.update(cx, |this, cx| {
                match result {
                    Ok(count) => {
                        this.set_flash(
                            i18n::format(this.preferences.language, "Imported {} feeds", count),
                            cx,
                        );
                    }
                    Err(error) => this.set_error(error),
                }
                this.load_snapshot(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::ui) fn export_opml(&mut self, cx: &mut Context<Self>) {
        let (reply, response) = oneshot::channel();
        self.services.send(Command::ExportOpml { reply });
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let result = response
                .await
                .unwrap_or_else(|_| Err("Background service stopped".to_string()));
            match result {
                Ok(content) => {
                    if let Some(file) = rfd::AsyncFileDialog::new()
                        .set_file_name("panda-reader.opml")
                        .add_filter("OPML", &["opml"])
                        .save_file()
                        .await
                    {
                        match file.write(content.as_bytes()).await {
                            Ok(()) => {
                                let _ = weak.update(cx, |this, cx| {
                                    this.set_flash(this.t("OPML exported"), cx);
                                    cx.notify();
                                });
                            }
                            Err(error) => {
                                let _ = weak.update(cx, |this, cx| {
                                    this.set_error(error.to_string());
                                    cx.notify();
                                });
                            }
                        }
                    }
                }
                Err(error) => {
                    let _ = weak.update(cx, |this, cx| {
                        this.set_error(error);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub(in crate::ui) fn upstream_provider_label(&self) -> Option<&'static str> {
        self.settings.library_source.provider().and_then(|kind| {
            self.settings
                .provider_settings
                .contains_key(&kind)
                .then_some(self.settings.library_source.label())
        })
    }
}
impl ReaderWindow {
    pub(in crate::ui) fn refresh_one_feed(&mut self, id: i64, cx: &mut Context<Self>) {
        self.start_refresh(Some(id), false, cx);
    }

    pub(in crate::ui) fn set_feed_auto_translate_titles(
        &mut self,
        id: i64,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        let (reply, response) = oneshot::channel();
        self.services
            .send(Command::SetFeedAutoTranslateTitles { id, enabled, reply });
        cx.spawn(async move |this, cx| {
            let result = response
                .await
                .unwrap_or_else(|_| Err("Background service stopped".into()));
            let _ = this.update(cx, |this, cx| match result {
                Ok(()) => {
                    if this.editor.feed_id == Some(id) {
                        this.editor.feed_id = None;
                    }
                    this.set_flash(
                        this.t(if enabled {
                            "Title auto-translation enabled for feed"
                        } else {
                            "Title auto-translation disabled for feed"
                        }),
                        cx,
                    );
                    this.load_snapshot(cx);
                }
                Err(error) => this.set_error(error),
            });
        })
        .detach();
    }
}

impl ReaderWindow {
    pub(in crate::ui) fn set_feed_reading_setting(
        &mut self,
        id: i64,
        setting: panda_core::FeedReadingSetting,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        let workspace = self.settings.library_source.workspace().to_owned();
        let (reply, response) = oneshot::channel();
        self.services.send(Command::SetFeedReadingSetting {
            id,
            setting,
            enabled,
            reply,
        });
        cx.spawn(async move |this, cx| {
            let result = response
                .await
                .unwrap_or_else(|_| Err("Background service stopped".into()));
            let _ = this.update(cx, |this, cx| {
                if this.settings.library_source.workspace() != workspace {
                    return;
                }
                match result {
                    Ok(()) => this.sidebar.update(cx, |sidebar, cx| {
                        if let Some(feed) = sidebar.feeds.iter_mut().find(|feed| feed.id == id) {
                            match setting {
                                panda_core::FeedReadingSetting::AutoExtractFullText => {
                                    feed.auto_extract_full_text = Some(enabled)
                                }
                                panda_core::FeedReadingSetting::AutoTranslate => {
                                    feed.auto_translate = enabled
                                }
                            }
                        }
                        cx.notify();
                    }),
                    Err(error) => this.set_error(error),
                }
                cx.notify();
            });
        })
        .detach();
    }
}
