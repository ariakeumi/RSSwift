use super::{
    config::AppConfig,
    i18n,
    preferences::{Language, LibrarySource, Preferences},
};
use crate::services::{
    self, AppServices, ArticleFetchNetwork, Command, SyncProgress, TitleTranslationInput,
    favicon::{
        FAVICON_RETRY_DELAY, feed_site_url, fetch_favicon, host_from_url, local_favicon_path,
    },
};
use anyhow::{Context as _, Result, anyhow};
use panda_core::{ArticleCursor, FeedReadingSetting, MarkField, PreparedArticle, Scope};
use panda_translate::TranslatorConfig;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    ffi::{CStr, CString, c_char},
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};
use tokio::sync::{oneshot, watch};

#[path = "article.rs"]
mod article;
#[path = "backup.rs"]
mod backup;

#[derive(Deserialize)]
struct Request {
    source: LibrarySource,
    #[serde(flatten)]
    operation: Operation,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Operation {
    Startup,
    SavePreferences {
        patch: Value,
    },
    SaveTranslator {
        patch: Value,
    },
    Snapshot {
        scope: Scope,
        search: String,
        limit: i64,
        after: Option<ArticleCursor>,
    },
    Article {
        id: i64,
        translated: bool,
    },
    CancelArticleWork {
        id: i64,
    },
    ReadingProgress {
        id: i64,
        progress: f32,
    },
    Mark {
        id: i64,
        field: MarkField,
        value: bool,
    },
    MarkAllRead {
        scope: Scope,
        search: String,
    },
    Refresh {
        force: bool,
        id: Option<i64>,
    },
    RefreshProgress,
    Extract {
        id: i64,
        force: bool,
    },
    Translate {
        id: i64,
        revision: i64,
    },
    TranslateTitles {
        items: Vec<TitleInput>,
        force: bool,
    },
    TranslationUsage,
    Image {
        url: String,
        referer: Option<String>,
    },
    FeedIcon {
        site_url: Option<String>,
        feed_url: String,
    },
    QuotePoster {
        id: i64,
        quote: String,
        translated: bool,
        dark: bool,
    },
    AddFeed {
        url: String,
    },
    RemoveFeed {
        id: i64,
    },
    EditFeed {
        id: i64,
        title: String,
        folder: Option<String>,
        feed_url: String,
        auto_translate_titles: bool,
    },
    FeedReadingSetting {
        id: i64,
        setting: FeedReadingSetting,
        enabled: bool,
    },
    ImportOpml {
        path: PathBuf,
    },
    ExportOpml {
        path: PathBuf,
    },
    Connect {
        endpoint: String,
        username: String,
        secret: String,
    },
    Disconnect,
    Plugins,
    ReloadPlugins,
    CommunityPlugins,
    InstallCommunityPlugin {
        id: String,
    },
    ImportPlugin {
        path: String,
    },
    RemovePlugin {
        id: String,
    },
    SetPluginEnabled {
        id: String,
        enabled: bool,
    },
    CheckUpdates,
    InstallUpdate {
        on_quit: bool,
    },
    ExportBackup {
        path: PathBuf,
        mode: panda_backup::BackupMode,
        password: String,
    },
    ImportBackup {
        path: PathBuf,
        password: String,
    },
    CloudTargets,
    SaveCloudTarget {
        index: Option<usize>,
        target: panda_backup::BackupTargetConfig,
    },
    RemoveCloudTarget {
        index: usize,
    },
    TestCloudTarget {
        target: panda_backup::BackupTargetConfig,
    },
    CloudHistory {
        index: usize,
    },
    UploadBackup {
        index: usize,
        mode: panda_backup::BackupMode,
        password: String,
    },
    DownloadBackup {
        index: usize,
        item: panda_backup::BackupItem,
        password: String,
    },
    DeleteCloudBackup {
        index: usize,
        item: panda_backup::BackupItem,
    },
}

#[derive(Deserialize)]
struct TitleInput {
    id: i64,
    title: String,
}

type FeedIconAttempt = Arc<tokio::sync::Mutex<Option<Instant>>>;

struct Backend {
    config: AppConfig,
    services: AppServices,
    settings: Mutex<()>,
    io: tokio::runtime::Runtime,
    icon_client: Arc<reqwest_client::ReqwestClient>,
    icon_attempts: Mutex<HashMap<String, FeedIconAttempt>>,
    ready_update: Mutex<Option<crate::updater::ReadyUpdate>>,
    refresh_progress: Mutex<HashMap<&'static str, watch::Receiver<SyncProgress>>>,
}

impl Backend {
    fn start() -> Result<Self> {
        let config = AppConfig::load()?;
        let preferences = &config.preferences;
        let services = AppServices::start(
            config.database.clone(),
            config.provider_settings_path.clone(),
            config.translator_path.clone(),
            config.data_dir.join("plugins"),
            preferences.library_source.workspace(),
            config.provider_settings.clone(),
            preferences.detailed_sync_logging,
            preferences.sync_log_retention_days,
            Self::network(preferences),
        );
        Ok(Self {
            config,
            services,
            settings: Mutex::new(()),
            io: tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .worker_threads(2)
                .build()?,
            icon_client: Arc::new(reqwest_client::ReqwestClient::user_agent(
                "PandaReader/0.1",
            )?),
            icon_attempts: Mutex::new(HashMap::new()),
            ready_update: Mutex::new(None),
            refresh_progress: Mutex::new(HashMap::new()),
        })
    }

    fn feed_icon(&self, site_url: Option<&str>, feed_url: &str) -> Result<Option<PathBuf>> {
        let Some(site_url) = feed_site_url(site_url, feed_url) else {
            return Ok(None);
        };
        let host = host_from_url(site_url.as_str()).context("Missing feed icon host")?;
        let icons_dir = self.config.data_dir.join("feed-icons");
        if let Some(path) = local_favicon_path(&icons_dir, host) {
            return Ok(Some(path));
        }
        if host == "invalid" || host.ends_with(".invalid") {
            return Ok(None);
        }
        let attempt = self
            .icon_attempts
            .lock()
            .map_err(|_| anyhow!("Feed icon cache is unavailable"))?
            .entry(host.to_owned())
            .or_default()
            .clone();
        self.io.block_on(async {
            let mut last_failure = attempt.lock().await;
            if let Some(path) = local_favicon_path(&icons_dir, host) {
                return Ok(Some(path));
            }
            if last_failure.is_some_and(|time| time.elapsed() < FAVICON_RETRY_DELAY) {
                return Ok(None);
            }
            let download = fetch_favicon(
                self.icon_client.clone(),
                host,
                site_url.as_str(),
                &icons_dir,
            );
            match tokio::time::timeout(Duration::from_secs(15), download).await {
                Ok(Ok(path)) => Ok(Some(path)),
                _ => {
                    *last_failure = Some(Instant::now());
                    Ok(None)
                }
            }
        })
    }

    fn network(preferences: &Preferences) -> ArticleFetchNetwork {
        ArticleFetchNetwork {
            mode: preferences.article_network_mode,
            proxy_url: preferences.article_proxy_url.clone(),
            trusted_fake_ip_ranges: preferences.trusted_proxy_fake_ip_ranges.clone(),
        }
    }

    fn preferences(&self) -> Preferences {
        Preferences::load(&self.config.preferences_path)
    }

    fn translator(&self) -> TranslatorConfig {
        TranslatorConfig::load(&self.config.translator_path)
            .unwrap_or_else(|_| self.config.translator_config.clone())
    }

    fn save_preferences(&self, patch: Value) -> Result<Preferences> {
        let _guard = self
            .settings
            .lock()
            .map_err(|_| anyhow!("Settings are unavailable"))?;
        let previous = self.preferences();
        let mut value = serde_json::to_value(&previous)?;
        merge(&mut value, patch)?;
        let preferences: Preferences = serde_json::from_value(value)?;
        let network = Self::network(&preferences);
        network.validate()?;
        preferences.save(&self.config.preferences_path)?;
        self.services
            .set_detailed_sync_logging(preferences.detailed_sync_logging);
        self.services
            .set_log_retention_days(preferences.sync_log_retention_days);
        self.services.set_article_fetch_network(network);
        if preferences.auto_translate_titles
            && preferences.only_translate_future_titles
            && !previous.only_translate_future_titles
        {
            self.ask(preferences.library_source, |reply| {
                Command::ResetTitleTranslationCutoffs { reply }
            })?;
        }
        Ok(preferences)
    }

    fn ask<T>(
        &self,
        source: LibrarySource,
        command: impl FnOnce(oneshot::Sender<std::result::Result<T, String>>) -> Command,
    ) -> Result<T> {
        let (reply, response) = oneshot::channel();
        self.services.send_in(source.workspace(), command(reply));
        response
            .blocking_recv()
            .context("RSSwift background services stopped")?
            .map_err(|error| anyhow!(error))
    }

    fn execute(&self, request: Request) -> Result<Value> {
        use Operation::*;

        let Request { source, operation } = request;
        match operation {
            Startup => {
                let providers =
                    panda_providers::load_settings(&self.config.provider_settings_path)?;
                Ok(json!({
                    "preferences": self.preferences(),
                    "providers": providers,
                    "translator": self.translator(),
                    "directory": self.config.data_dir,
                    "version": env!("CARGO_PKG_VERSION")
                }))
            }
            SavePreferences { patch } => value(self.save_preferences(patch)?),
            SaveTranslator { patch } => {
                let _guard = self
                    .settings
                    .lock()
                    .map_err(|_| anyhow!("Settings are unavailable"))?;
                let mut value = serde_json::to_value(self.translator())?;
                merge(&mut value, patch)?;
                serde_json::from_value::<TranslatorConfig>(value)?
                    .save(&self.config.translator_path)?;
                ack()
            }
            Snapshot {
                scope,
                search,
                limit,
                after,
            } => {
                let include_feeds = after.is_none();
                value(self.ask(source, |reply| Command::Snapshot {
                    scope,
                    search,
                    limit: limit.clamp(1, 200),
                    after,
                    include_feeds,
                    reply,
                })?)
            }
            Article { id, translated } => {
                let preferences = self.preferences();
                let article = self.ask(source, |reply| Command::Article {
                    id,
                    show_translation: translated,
                    translation_layout: preferences.translation_layout,
                    hide_images: preferences.hide_images,
                    paragraph_indent: preferences.paragraph_indent,
                    reply,
                })?;
                Ok(article_value(article))
            }
            CancelArticleWork { id } => {
                self.services.cancel_article_work_in(source.workspace(), id);
                ack()
            }
            ReadingProgress { id, progress } => {
                self.ask(source, |reply| Command::SaveReadingProgress {
                    id,
                    progress,
                    reply,
                })?;
                ack()
            }
            Mark { id, field, value } => {
                self.ask(source, |reply| Command::Mark {
                    id,
                    field,
                    value,
                    reply,
                })?;
                ack()
            }
            MarkAllRead { scope, search } => {
                value(self.ask(source, |reply| Command::MarkAllRead {
                    scope,
                    search,
                    reply,
                })?)
            }
            Refresh { force, id } => {
                let workspace = source.workspace();
                let (progress, receiver) = watch::channel(SyncProgress::Starting);
                {
                    let mut updates = self
                        .refresh_progress
                        .lock()
                        .map_err(|_| anyhow!("Sync progress is unavailable"))?;
                    anyhow::ensure!(
                        !updates.contains_key(workspace),
                        "This library is already syncing"
                    );
                    updates.insert(workspace, receiver);
                }
                let result = self.ask(source, |reply| match id {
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
                });
                self.refresh_progress
                    .lock()
                    .map_err(|_| anyhow!("Sync progress is unavailable"))?
                    .remove(workspace);
                let count = result?;
                let last_refresh_at = if id.is_none() {
                    self.save_preferences(
                        json!({"last_refresh_at": chrono::Utc::now().to_rfc3339()}),
                    )?
                    .last_refresh_at
                } else {
                    None
                };
                Ok(json!({"count": count, "last_refresh_at": last_refresh_at}))
            }
            RefreshProgress => {
                let language = self.preferences().language;
                let updates = self
                    .refresh_progress
                    .lock()
                    .map_err(|_| anyhow!("Sync progress is unavailable"))?;
                let label = updates.get(source.workspace()).map(|progress| {
                    super::sync_status::progress_label(language, &progress.borrow())
                });
                Ok(json!({"label": label}))
            }
            Extract { id, force } => {
                let extractor = self.preferences().content_extractor;
                self.ask(source, |reply| Command::Extract {
                    id,
                    force,
                    extractor,
                    reply,
                })?;
                ack()
            }
            Translate { id, revision } => {
                let preferences = self.preferences();
                let translator = self.translator();
                anyhow::ensure!(
                    translator.is_configured(),
                    "Configure translation in Settings first"
                );
                let (progress, _) = tokio::sync::mpsc::unbounded_channel();
                let result = self.ask(source, |reply| Command::Translate {
                    id,
                    target_lang: preferences.translation_language.translator_code().into(),
                    content_revision: revision,
                    translator_id: translator.cache_id(),
                    translation_layout: preferences.translation_layout,
                    hide_images: preferences.hide_images,
                    paragraph_indent: preferences.paragraph_indent,
                    progress,
                    reply,
                })?;
                Ok(article_value(result))
            }
            TranslateTitles { items, force } => {
                let target_lang = self
                    .preferences()
                    .translation_language
                    .translator_code()
                    .into();
                let outcome = self.ask(source, |reply| Command::TranslateTitles {
                    items: items
                        .into_iter()
                        .map(|item| TitleTranslationInput {
                            id: item.id,
                            title: item.title,
                        })
                        .collect(),
                    target_lang,
                    force,
                    reply,
                })?;
                if let Some(services::TitleTranslationStatus::Error(error)) = outcome.status {
                    return Err(anyhow!(error));
                }
                ack()
            }
            TranslationUsage => {
                value(self.ask(source, |reply| Command::TranslationUsage { reply })?)
            }
            Image { url, referer } => {
                let bytes = self.io.block_on(services::fetch_reader_image(
                    &url,
                    referer.as_deref(),
                    &Self::network(&self.preferences()),
                ))?;
                let (bytes, mime) = match image::guess_format(&bytes).ok() {
                    Some(image::ImageFormat::Png) => (bytes, "image/png"),
                    Some(image::ImageFormat::Jpeg) => (bytes, "image/jpeg"),
                    Some(image::ImageFormat::Gif) => (bytes, "image/gif"),
                    Some(image::ImageFormat::WebP) => (bytes, "image/webp"),
                    Some(image::ImageFormat::Avif) => (bytes, "image/avif"),
                    _ => (
                        services::article_images::decode_article_image(&bytes)
                            .map_err(|error| anyhow!(error))?,
                        "image/png",
                    ),
                };
                use base64::{Engine, engine::general_purpose::STANDARD};
                Ok(json!({"bytes": STANDARD.encode(bytes), "mime": mime}))
            }
            FeedIcon { site_url, feed_url } => {
                Ok(json!({"path": self.feed_icon(site_url.as_deref(), &feed_url)?}))
            }
            QuotePoster {
                id,
                quote,
                translated,
                dark,
            } => {
                anyhow::ensure!(!quote.trim().is_empty(), "Select text in the article first");
                anyhow::ensure!(quote.chars().count() <= 1200, "Select a shorter quote");
                let preferences = self.preferences();
                let article = self.ask(source, |reply| Command::Article {
                    id,
                    show_translation: translated,
                    translation_layout: preferences.translation_layout,
                    hide_images: preferences.hide_images,
                    paragraph_indent: preferences.paragraph_indent,
                    reply,
                })?;
                use crate::app::quote_poster::{PosterPalette, png};
                let palette = if dark {
                    PosterPalette {
                        background: 0x202124,
                        foreground: 0xf2f2f7,
                        accent: 0x80baff,
                        muted: 0xa9a9ae,
                        border: 0x36363a,
                    }
                } else {
                    PosterPalette {
                        background: 0xffffff,
                        foreground: 0x1d1d1f,
                        accent: 0x1765c1,
                        muted: 0x626267,
                        border: 0xe6e6ea,
                    }
                };
                let title = if translated {
                    article
                        .article
                        .translated_title
                        .as_deref()
                        .unwrap_or(&article.article.summary.title)
                } else {
                    &article.article.summary.title
                };
                let bytes = png(
                    &quote,
                    title,
                    &article.article.summary.feed_title,
                    article.article.url.as_deref(),
                    &article.body_html,
                    None,
                    palette,
                )
                .map_err(|error| anyhow!(error))?;
                use base64::{Engine, engine::general_purpose::STANDARD};
                value(STANDARD.encode(bytes))
            }
            AddFeed { url } => {
                self.ask(source, |reply| Command::AddFeed { url, reply })?;
                ack()
            }
            RemoveFeed { id } => {
                self.ask(source, |reply| Command::RemoveFeed { id, reply })?;
                ack()
            }
            EditFeed {
                id,
                title,
                folder,
                feed_url,
                auto_translate_titles,
            } => {
                self.ask(source, |reply| Command::UpdateFeed {
                    id,
                    title,
                    folder,
                    feed_url,
                    auto_translate_titles,
                    reply,
                })?;
                ack()
            }
            FeedReadingSetting {
                id,
                setting,
                enabled,
            } => {
                self.ask(source, |reply| Command::SetFeedReadingSetting {
                    id,
                    setting,
                    enabled,
                    reply,
                })?;
                ack()
            }
            ImportOpml { path } => {
                let content = std::fs::read_to_string(path)?;
                value(self.ask(source, |reply| Command::ImportOpml { content, reply })?)
            }
            ExportOpml { path } => {
                let content = self.ask(source, |reply| Command::ExportOpml { reply })?;
                std::fs::write(path, content)?;
                ack()
            }
            Connect {
                endpoint,
                username,
                secret,
            } => {
                let kind = source.provider().context("Choose a provider first")?;
                let outcome = self.ask(source, |reply| Command::Connect {
                    kind,
                    endpoint,
                    username,
                    secret,
                    reply,
                })?;
                value(outcome.account_name)
            }
            Disconnect => {
                let kind = source.provider().context("Choose a provider first")?;
                self.ask(source, |reply| Command::Disconnect { kind, reply })?;
                ack()
            }
            Plugins => value(self.ask(source, |reply| Command::PluginList { reply })?),
            ReloadPlugins => value(self.ask(source, |reply| Command::ReloadPlugins { reply })?),
            CommunityPlugins => {
                value(self.ask(source, |reply| Command::CommunityPluginCatalog { reply })?)
            }
            InstallCommunityPlugin { id } => value(self.ask(source, |reply| {
                Command::InstallCommunityPlugin { id, reply }
            })?),
            ImportPlugin { path } => value(self.ask(source, |reply| Command::ImportPlugin {
                source: path,
                reply,
            })?),
            RemovePlugin { id } => {
                value(self.ask(source, |reply| Command::RemovePlugin { id, reply })?)
            }
            SetPluginEnabled { id, enabled } => value(self.ask(source, |reply| {
                Command::SetPluginEnabled { id, enabled, reply }
            })?),
            CheckUpdates => self.check_updates(),
            InstallUpdate { on_quit } => {
                let update = self
                    .ready_update
                    .lock()
                    .map_err(|_| anyhow!("Updates are unavailable"))?;
                let update = update.as_ref().context("No update is ready")?;
                let path = &self.config.data_dir;
                if on_quit {
                    crate::updater::save_for_next_launch(path, update)
                } else {
                    crate::updater::launch_now(path, update)
                }
                .map_err(|error| anyhow!(error))?;
                ack()
            }
            ExportBackup {
                path,
                mode,
                password,
            } => {
                self.export_backup(&path, mode, &password)?;
                ack()
            }
            ImportBackup { path, password } => self.import_backup(&path, &password),
            CloudTargets => value(self.cloud_targets()?),
            SaveCloudTarget { index, target } => {
                let _guard = self
                    .settings
                    .lock()
                    .map_err(|_| anyhow!("Settings are unavailable"))?;
                let mut targets = self.cloud_targets()?;
                if let Some(index) = index {
                    *targets
                        .get_mut(index)
                        .context("Cloud target no longer exists")? = target;
                } else {
                    targets.push(target);
                }
                self.save_cloud_targets(&targets)?;
                value(targets)
            }
            RemoveCloudTarget { index } => {
                let _guard = self
                    .settings
                    .lock()
                    .map_err(|_| anyhow!("Settings are unavailable"))?;
                let mut targets = self.cloud_targets()?;
                anyhow::ensure!(index < targets.len(), "Cloud target no longer exists");
                targets.remove(index);
                self.save_cloud_targets(&targets)?;
                value(targets)
            }
            TestCloudTarget { target } => {
                self.io
                    .block_on(panda_backup::RemoteStorage::new(&target)?.test_connection())?;
                ack()
            }
            CloudHistory { index } => value(self.io.block_on(self.cloud(index)?.list())?),
            UploadBackup {
                index,
                mode,
                password,
            } => {
                anyhow::ensure!(
                    password.chars().count() >= 8,
                    "Use at least eight characters for the backup password"
                );
                let scratch = tempfile::tempdir()?;
                let filename = panda_backup::suggested_filename(mode);
                let archive = scratch.path().join(&filename);
                self.export_backup(&archive, mode, &password)?;
                let mode = match mode {
                    panda_backup::BackupMode::Config => "config",
                    panda_backup::BackupMode::Full => "full",
                };
                value(self.io.block_on(self.cloud(index)?.upload(
                    &archive,
                    &filename,
                    mode,
                    &chrono::Utc::now().to_rfc3339(),
                ))?)
            }
            DownloadBackup {
                index,
                item,
                password,
            } => {
                let scratch = tempfile::tempdir()?;
                let path = scratch.path().join("download.pdbk");
                self.io
                    .block_on(self.cloud(index)?.download(&item, &path))?;
                self.import_backup(&path, &password)
            }
            DeleteCloudBackup { index, item } => {
                self.io.block_on(self.cloud(index)?.delete(&item))?;
                ack()
            }
        }
    }

    fn check_updates(&self) -> Result<Value> {
        use crate::updater::UpdateStatus;
        let (events, mut response) = tokio::sync::mpsc::unbounded_channel();
        crate::updater::start_check(self.config.data_dir.clone(), events);
        while let Some(status) = response.blocking_recv() {
            match status {
                UpdateStatus::Ready(update) => {
                    let info = json!({"status": "ready", "version": update.version, "url": update.release_url});
                    *self
                        .ready_update
                        .lock()
                        .map_err(|_| anyhow!("Updates are unavailable"))? = Some(update);
                    return Ok(info);
                }
                UpdateStatus::ManualRequired {
                    version,
                    reason,
                    release_url,
                } => {
                    return Ok(
                        json!({"status": "manual", "version": version, "message": reason, "url": release_url}),
                    );
                }
                UpdateStatus::UpToDate => return Ok(json!({"status": "current"})),
                UpdateStatus::Failed(error) => return Err(anyhow!(error)),
                _ => {}
            }
        }
        Err(anyhow!("An update check is already in progress"))
    }
}

fn value<T: Serialize>(value: T) -> Result<Value> {
    Ok(serde_json::to_value(value)?)
}

fn ack() -> Result<Value> {
    Ok(json!({}))
}

fn merge(value: &mut Value, patch: Value) -> Result<()> {
    let target = value.as_object_mut().context("Invalid settings")?;
    let patch = patch.as_object().context("Invalid settings change")?;
    for (key, entry) in patch {
        anyhow::ensure!(target.contains_key(key), "Unknown setting: {key}");
        target.insert(key.clone(), entry.clone());
    }
    Ok(())
}

fn article_value(prepared: PreparedArticle) -> Value {
    let article = prepared.article;
    json!({
        "summary": article.summary,
        "revision": article.content_revision,
        "url": article.url,
        "blocks": article::article_blocks(&prepared.body_html, article.url.as_deref().or(article.summary.url.as_deref())),
        "reading_progress": prepared.reading_progress,
        "extracted": article.extracted_html.is_some(),
        "translated": article.translated_html.is_some(),
        "translated_title": article.translated_title,
        "translated_lang": article.translated_lang,
    })
}

fn c_string(value: String) -> *mut c_char {
    CString::new(value.replace('\0', "\\0"))
        .expect("interior nulls were removed")
        .into_raw()
}

// The input is a Swift-owned C string. Swift frees the returned Rust allocation
// with readers_native_free after copying it.
#[unsafe(no_mangle)]
unsafe extern "C" fn readers_native_request(request: *const c_char) -> *mut c_char {
    static BACKEND: OnceLock<Backend> = OnceLock::new();
    static STARTUP: Mutex<()> = Mutex::new(());
    let outcome = std::panic::catch_unwind(|| -> Result<Value> {
        let request = unsafe { CStr::from_ptr(request) }.to_str()?;
        let request = serde_json::from_str(request)?;
        if let Some(backend) = BACKEND.get() {
            return backend.execute(request);
        }
        let guard = STARTUP
            .lock()
            .map_err(|_| anyhow!("RSSwift startup is unavailable"))?;
        if BACKEND.get().is_none() {
            let backend = Backend::start()?;
            let _ = BACKEND.set(backend);
        }
        drop(guard);
        BACKEND
            .get()
            .context("RSSwift startup did not complete")?
            .execute(request)
    });
    let reply = match outcome {
        Ok(Ok(result)) => json!({"value": result}),
        Ok(Err(error)) => {
            json!({"error": services::redact_diagnostic_message(&format!("{error:#}"))})
        }
        Err(_) => json!({"error": "RSSwift background services encountered an unexpected error"}),
    };
    c_string(reply.to_string())
}

#[unsafe(no_mangle)]
unsafe extern "C" fn readers_native_free(response: *mut c_char) {
    drop(unsafe { CString::from_raw(response) });
}

#[unsafe(no_mangle)]
unsafe extern "C" fn readers_native_localize(
    language: *const c_char,
    text: *const c_char,
    is_error: bool,
) -> *mut c_char {
    let language = unsafe { CStr::from_ptr(language) }.to_string_lossy();
    let text = unsafe { CStr::from_ptr(text) }.to_string_lossy();
    let language = serde_json::from_value::<Language>(json!(language)).unwrap_or_default();
    if is_error {
        c_string(i18n::error(language, text.into_owned()))
    } else {
        c_string(i18n::native_text(language, &text).to_string())
    }
}
