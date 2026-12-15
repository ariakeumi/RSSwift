use super::{Backend, LibrarySource, Preferences};
use crate::{
    app::backup::{stage_full_restore, write_backup_archive},
    services::Command,
};
use anyhow::{Context as _, Result, anyhow};
use panda_backup::{BackupMode, BackupTargetConfig, RemoteStorage};
use serde_json::{Value, json};
use std::path::Path;

impl Backend {
    pub(super) fn export_backup(
        &self,
        path: &Path,
        mode: BackupMode,
        password: &str,
    ) -> Result<()> {
        anyhow::ensure!(
            password.is_empty() || password.chars().count() >= 8,
            "Use at least eight characters for the backup password"
        );
        let scratch = tempfile::tempdir()?;
        let archive = scratch.path().join("export.pdbk");
        let providers = panda_providers::load_settings(&self.config.provider_settings_path)?;
        write_backup_archive(
            &self.config.data_dir,
            mode,
            &archive,
            serde_json::to_vec(&panda_backup::safe_preferences(&serde_json::to_value(
                self.preferences(),
            )?))?,
            serde_json::to_vec(&panda_backup::safe_translator_config(
                &serde_json::to_value(self.translator())?,
            ))?,
            serde_json::to_vec(&panda_backup::safe_provider_hints(&serde_json::to_value(
                providers,
            )?))?,
            scratch.path(),
        )?;
        let parent = path.parent().context("Select a backup destination")?;
        let output = tempfile::NamedTempFile::new_in(parent)?;
        if password.is_empty() {
            std::fs::copy(&archive, output.path())?;
        } else {
            panda_backup::encrypt_file(&archive, output.path(), password)?;
        }
        output.persist(path)?;
        Ok(())
    }

    pub(super) fn import_backup(&self, path: &Path, password: &str) -> Result<Value> {
        let scratch = tempfile::tempdir()?;
        let encrypted = panda_backup::is_age_encrypted_file(path)?;
        let decrypted = scratch.path().join("import.pdbk");
        let archive_path = if encrypted {
            anyhow::ensure!(!password.is_empty(), "Enter the backup password");
            panda_backup::decrypt_file(path, &decrypted, password)?;
            &decrypted
        } else {
            path
        };
        let archive = panda_backup::read_archive(archive_path)?;
        let _guard = self
            .settings
            .lock()
            .map_err(|_| anyhow!("Settings are unavailable"))?;
        if archive.manifest.mode == BackupMode::Full {
            stage_full_restore(&self.config.data_dir, archive)?;
            return Ok(json!({"restart": true}));
        }
        let feeds = serde_json::from_slice(
            archive
                .files
                .get("local-feeds.json")
                .context("Backup subscriptions are missing")?,
        )?;
        let mut preferences: Preferences = serde_json::from_slice(
            archive
                .files
                .get("preferences.json")
                .context("Backup preferences are missing")?,
        )?;
        preferences.library_source = LibrarySource::Local;
        preferences.last_refresh_at = None;
        let network = Self::network(&preferences);
        network.validate()?;

        let mut translator = serde_json::to_value(self.translator())?;
        if let Some(public) = archive.files.get("translator-public.json") {
            let public = panda_backup::safe_translator_config(&serde_json::from_slice(public)?);
            super::merge(&mut translator, public)?;
        }
        let translator = serde_json::from_value::<panda_translate::TranslatorConfig>(translator)?;
        let count = self.ask(LibrarySource::Local, |reply| Command::ImportBackupFeeds {
            feeds,
            reply,
        })?;
        preferences.save(&self.config.preferences_path)?;
        translator.save(&self.config.translator_path)?;
        self.services.set_article_fetch_network(network);
        self.services
            .set_detailed_sync_logging(preferences.detailed_sync_logging);
        self.services
            .set_log_retention_days(preferences.sync_log_retention_days);
        Ok(json!({"restart": false, "count": count}))
    }

    pub(super) fn cloud_targets(&self) -> Result<Vec<BackupTargetConfig>> {
        panda_backup::load_targets(&self.config.data_dir.join("backup-targets.json"))
    }

    pub(super) fn save_cloud_targets(&self, targets: &[BackupTargetConfig]) -> Result<()> {
        panda_backup::save_targets(&self.config.data_dir.join("backup-targets.json"), targets)
    }

    pub(super) fn cloud(&self, index: usize) -> Result<RemoteStorage> {
        let targets = self.cloud_targets()?;
        RemoteStorage::new(
            targets
                .get(index)
                .context("Cloud target no longer exists")?,
        )
    }
}
