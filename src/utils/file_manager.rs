use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use serde::Serialize;

use crate::utils::AppSettings;

pub struct FileManager;

impl FileManager {
    fn app_root_path() -> Result<PathBuf> {
        let mut doc =
            dirs::document_dir().context("Could not determine user document directory")?;
        doc.push(AppSettings::APP_NAME);
        fs::create_dir_all(&doc)
            .with_context(|| format!("Failed to create app directory at {:?}", doc))?;
        Ok(doc)
    }

    pub fn save_app_settings(app_settings: &AppSettings) -> Result<()> {
        let path = Self::app_settings_path()?;
        nannou::io::save_to_json(&path, app_settings)
            .with_context(|| format!("Failed to save settings to {:?}", path))?;
        Ok(())
    }

    pub fn app_settings_path() -> Result<PathBuf> {
        let mut path = Self::app_root_path()?;
        path.push("settings.json");
        Ok(path)
    }

    pub fn receivers_path() -> Result<PathBuf> {
        let mut path = Self::app_root_path()?;
        path.push("receivers.json");
        Ok(path)
    }

    pub fn save_json_to_path<T: Serialize>(path: &Path, value: &T) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create directory at {:?}", parent))?;
        }
        nannou::io::save_to_json(path, value)
            .with_context(|| format!("Failed to save JSON to {:?}", path))?;
        Ok(())
    }
}
