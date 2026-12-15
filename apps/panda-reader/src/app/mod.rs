//! Application startup and dependency assembly.

pub(crate) mod backup;
mod config;
#[cfg(target_os = "macos")]
pub(crate) mod macos;
pub(crate) mod preferences;
pub(crate) mod quote_poster;
pub(crate) mod window_chrome;

use crate::{services::AppServices, ui};
use config::AppConfig;
use gpui_kit::{component::TitleBar, *};
use std::{borrow::Cow, path::PathBuf, rc::Rc};

gpui_kit::assets::icon_assets!(
    pub(crate) ExtraIcons,
    [
        PanelLeft,
        Plus,
        RefreshCw,
        Folder,
        Settings,
        Palette,
        Info,
        X,
        List,
        Puzzle,
        Image,
        ImageOff,
        Star,
        Bookmark,
        BookmarkCheck,
        Share,
    ]
);

struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(bytes) = ExtraIcons.load(path)? {
            return Ok(Some(bytes));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = gpui_kit::assets::Assets.list(path)?;
        paths.extend(ExtraIcons.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

pub fn run() {
    let config = match AppConfig::load() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("Could not start Readers: {error:#}");
            return;
        }
    };
    let AppConfig {
        data_dir,
        database,
        preferences_path,
        provider_settings_path,
        translator_path,
        preferences,
        provider_settings,
        translator_config,
        _instance_lock,
    } = config;
    let services = AppServices::start(
        database,
        provider_settings_path.clone(),
        translator_path.clone(),
        data_dir.join("plugins"),
        preferences.library_source.workspace(),
        provider_settings.clone(),
        preferences.detailed_sync_logging,
        preferences.sync_log_retention_days,
        crate::services::ArticleFetchNetwork {
            mode: preferences.article_network_mode,
            proxy_url: preferences.article_proxy_url.clone(),
            trusted_fake_ip_ranges: preferences.trusted_proxy_fake_ip_ranges.clone(),
        },
    );
    let launch = Rc::new(ReaderApplication {
        services,
        data_dir,
        preferences_path,
        provider_settings_path,
        translator_path,
    });
    let reopen = launch.clone();
    let application = gpui_kit::application()
        .with_assets(AppAssets)
        .with_quit_mode(QuitMode::LastWindowClosed);
    application.on_reopen(move |cx| reopen.open(cx));
    application.run(move |cx| {
        gpui_kit::init(cx);
        cx.text_system()
            .add_fonts(vec![
                Cow::Borrowed(include_bytes!("../../assets/fonts/SourceSans3-Regular.ttf")),
                Cow::Borrowed(include_bytes!(
                    "../../assets/fonts/SourceSans3-Semibold.ttf"
                )),
                Cow::Borrowed(include_bytes!(
                    "../../assets/fonts/SourceSerif4-Regular.ttf"
                )),
                Cow::Borrowed(include_bytes!(
                    "../../assets/fonts/SourceSerif4-Semibold.ttf"
                )),
                Cow::Borrowed(include_bytes!("../../assets/fonts/Inter-Regular.ttf")),
                Cow::Borrowed(include_bytes!("../../assets/fonts/Inter-Medium.ttf")),
                Cow::Borrowed(include_bytes!("../../assets/fonts/Inter-SemiBold.ttf")),
                Cow::Borrowed(include_bytes!(
                    "../../assets/fonts/PandaReaderCJK-Regular.ttf"
                )),
            ])
            .expect("failed to load bundled fonts");
        let cjk_font_id = cx.text_system().resolve_font(&font("Panda Reader CJK"));
        assert!(
            cx.text_system()
                .get_font_for_id(cjk_font_id)
                .is_some_and(|face| face.family.as_ref() == "Panda Reader CJK"),
            "failed to resolve bundled CJK fallback family"
        );
        ui::theme::apply_theme(&preferences.theme, cx);
        ui::bind_keys(&preferences, cx);
        #[cfg(target_os = "macos")]
        {
            ui::menus::init(preferences.language, cx);
            let launch = launch.clone();
            cx.on_action(move |_: &ui::menus::OpenMainWindow, cx| launch.open(cx));
        }
        let image_client = reqwest_client::ReqwestClient::user_agent("PandaReader/0.1")
            .expect("failed to configure image requests");
        cx.set_http_client(std::sync::Arc::new(image_client));
        launch.create(preferences, translator_config, provider_settings, cx);
    });
}

/// Share services and startup paths when opening or activating the reader window.
struct ReaderApplication {
    services: AppServices,
    data_dir: PathBuf,
    preferences_path: PathBuf,
    provider_settings_path: PathBuf,
    translator_path: PathBuf,
}

impl ReaderApplication {
    fn open(&self, cx: &mut App) {
        if let Some(window) = cx.windows().first().copied() {
            let _ = window.update(cx, |_, window, cx| {
                window.activate_window();
                cx.activate(true);
            });
            return;
        }
        self.create(
            preferences::Preferences::load(&self.preferences_path),
            panda_translate::TranslatorConfig::load(&self.translator_path).unwrap_or_default(),
            panda_providers::load_settings(&self.provider_settings_path).unwrap_or_default(),
            cx,
        );
    }

    fn create(
        &self,
        preferences: preferences::Preferences,
        translator_config: panda_translate::TranslatorConfig,
        provider_settings: panda_providers::ProviderSettingsMap,
        cx: &mut App,
    ) {
        let preferences_path = self.preferences_path.clone();
        let translator_path = self.translator_path.clone();
        let data_dir = self.data_dir.clone();
        self.services
            .set_workspace(preferences.library_source.workspace());
        ui::theme::apply_theme(&preferences.theme, cx);
        let services = self.services.clone();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(
                size(
                    px(if cfg!(target_os = "macos") {
                        1320.
                    } else {
                        1160.
                    }),
                    px(if cfg!(target_os = "macos") {
                        820.
                    } else {
                        760.
                    }),
                ),
                cx,
            )),
            window_min_size: Some(size(
                px(if cfg!(target_os = "macos") {
                    window_chrome::MAC_MIN_WIDTH
                } else {
                    820.
                }),
                px(if cfg!(target_os = "macos") {
                    window_chrome::MAC_MIN_HEIGHT
                } else {
                    520.
                }),
            )),
            window_decorations: Some(WindowDecorations::Client),
            app_id: Some("li.baka.reader".into()),
            icon: Some(std::sync::Arc::new(
                image::load_from_memory(include_bytes!("../../assets/app-icon.png"))
                    .expect("failed to decode Readers icon")
                    .into_rgba8(),
            )),
            ..if cfg!(target_os = "macos") {
                WindowOptions {
                    window_background: WindowBackgroundAppearance::Blurred,
                    titlebar: Some(TitlebarOptions {
                        title: None,
                        appears_transparent: true,
                        // AppKit's unified toolbar owns traffic-light layout,
                        // including the native full-screen transition.
                        traffic_light_position: None,
                    }),
                    is_movable: true,
                    is_resizable: true,
                    is_minimizable: true,
                    app_owns_titlebar_drag: true,
                    ..WindowOptions::default()
                }
            } else {
                TitleBar::window_options()
            }
        };
        cx.open_window(options, move |window, cx| {
            window.set_window_title("Readers");
            let reader = cx.new(|cx| {
                ui::ReaderWindow::new(
                    window,
                    cx,
                    services.clone(),
                    preferences_path.clone(),
                    preferences.clone(),
                    translator_path.clone(),
                    translator_config.clone(),
                    provider_settings.clone(),
                    data_dir.clone(),
                )
            });
            reader.read(cx).focus_handle(cx).focus(window, cx);
            cx.new(|cx| {
                let root = gpui_kit::base::Root::new(reader, window, cx);
                // Override the component layer's opaque root surface so the
                // native blurred window background reaches the sidebar.
                #[cfg(target_os = "macos")]
                let root = root.bg(transparent_black());
                root
            })
        })
        .expect("failed to open Readers window");
        cx.activate(true);
    }
}
