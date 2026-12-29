//! Serde response models for the CurseForge Core API v1 (`https://api.curseforge.com/v1`).

use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) struct CfDataResponse<T> {
    pub data: T,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CfSearchResponse {
    #[serde(default)]
    pub data: Vec<CfMod>,
    #[serde(default)]
    pub pagination: CfPagination,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CfPagination {
    #[serde(default)]
    pub index: u32,
    #[serde(default)]
    pub page_size: u32,
    #[serde(default)]
    pub total_count: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CfCategory {
    pub id: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub is_class: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CfModLinks {
    #[serde(default)]
    pub website_url: Option<String>,
    #[serde(default)]
    pub wiki_url: Option<String>,
    #[serde(default)]
    pub issues_url: Option<String>,
    #[serde(default)]
    pub source_url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CfModAsset {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CfModAuthor {
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CfFileIndex {
    #[serde(default)]
    pub game_version: String,
    #[serde(default)]
    pub mod_loader: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CfMod {
    pub id: u64,
    #[serde(default)]
    pub class_id: Option<u32>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub links: Option<CfModLinks>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub download_count: u64,
    #[serde(default)]
    pub thumbs_up_count: u64,
    #[serde(default)]
    pub categories: Vec<CfCategory>,
    #[serde(default)]
    pub authors: Vec<CfModAuthor>,
    #[serde(default)]
    pub logo: Option<CfModAsset>,
    #[serde(default)]
    pub screenshots: Vec<CfModAsset>,
    #[serde(default)]
    pub latest_files: Vec<CfFile>,
    #[serde(default)]
    pub latest_files_indexes: Vec<CfFileIndex>,
    #[serde(default)]
    pub date_created: String,
    #[serde(default)]
    pub date_modified: String,
    #[serde(default)]
    pub date_released: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CfFileHash {
    #[serde(default)]
    pub value: String,
    /// `1` = SHA1, `2` = MD5.
    #[serde(default)]
    pub algo: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CfFileDependency {
    pub mod_id: u64,
    /// `1` = EmbeddedLibrary, `2` = OptionalDependency, `3` = RequiredDependency,
    /// `4` = Tool, `5` = Incompatible, `6` = Include.
    #[serde(default)]
    pub relation_type: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CfFile {
    pub id: u64,
    pub mod_id: u64,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub file_name: String,
    /// `1` = Release, `2` = Beta, `3` = Alpha.
    #[serde(default)]
    pub release_type: u32,
    #[serde(default)]
    pub file_date: String,
    #[serde(default)]
    pub file_length: u64,
    #[serde(default)]
    pub download_count: u64,
    /// `None` when author disabled third-party launcher distribution (`allowModDistribution == false`).
    #[serde(default)]
    pub download_url: Option<String>,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub hashes: Vec<CfFileHash>,
    #[serde(default)]
    pub dependencies: Vec<CfFileDependency>,
    #[serde(default)]
    pub file_fingerprint: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CfFingerprintMatchesResult {
    #[serde(default)]
    pub exact_matches: Vec<CfFingerprintMatch>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CfFingerprintMatch {
    pub id: u64,
    pub file: CfFile,
    #[serde(default)]
    pub latest_files: Vec<CfFile>,
}
