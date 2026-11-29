use std::{fs, path::PathBuf};

use anyhow::{Context, Result};
use chrono::Local;

use crate::utils::AppSettings;

pub struct FileManager;

impl FileManager {
    pub fn app_root_path() -> Result<PathBuf> {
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

    pub fn presets_dir() -> Result<PathBuf> {
        let mut path = Self::app_root_path()?;
        path.push("presets");
        fs::create_dir_all(&path)
            .with_context(|| format!("Failed to create presets directory at {:?}", path))?;
        Ok(path)
    }

    pub fn preset_path(name: &str) -> Result<PathBuf> {
        let mut path = Self::presets_dir()?;
        let clean_name = name
            .trim()
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>();
        let filename = if clean_name.is_empty() {
            "preset.json".to_string()
        } else if clean_name.ends_with(".json") {
            clean_name
        } else {
            format!("{clean_name}.json")
        };
        path.push(filename);
        Ok(path)
    }

    pub fn list_presets() -> Result<Vec<PathBuf>> {
        let dir = Self::presets_dir()?;
        let mut files = Vec::new();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                files.push(path);
            }
        }
        files.sort();
        Ok(files)
    }

    pub fn next_screenshot_path() -> Result<PathBuf> {
        let mut path = Self::app_root_path()?;
        path.push("screenshots");
        fs::create_dir_all(&path)
            .with_context(|| format!("Failed to create screenshots directory at {:?}", path))?;
        let stamp = Local::now().format("%Y%m%d_%H%M%S_%3f");
        path.push(format!("welosa2_{stamp}.png"));
        Ok(path)
    }
}
