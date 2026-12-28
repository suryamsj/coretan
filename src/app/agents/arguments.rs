//! Isian tiap alat. Nama yang salah ketik ditolak dengan pesan yang jelas, bukan diabaikan.
use crate::domain::Id;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::fmt::Debug;

pub fn read<T: DeserializeOwned>(args: Value) -> Result<T, String> {
    serde_json::from_value(args).map_err(|e| format!("The arguments don't fit: {e}"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnPage {
    pub page: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Search {
    pub search: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Load {
    pub requests_per_second: Option<f32>,
    pub page: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FromText {
    pub text: String,
    pub logos: Option<bool>,
    pub page: Option<usize>,
}

#[derive(Deserialize, Clone, PartialEq, Eq, Hash, Debug)]
#[serde(untagged)]
pub enum Target {
    Id(Id),
    Key(String),
}

/// Semua yang bisa diatur di shape dan konektor. Mana yang cocok, dicek waktu dipakai.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Fields {
    pub id: Option<Id>,
    pub key: Option<String>,
    pub shape: Option<String>,
    pub text: Option<String>,
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub logo: Option<String>,
    pub simulation: Option<Map<String, Value>>,
    pub lanes: Option<Vec<String>>,
    pub stroke: Option<String>,
    pub fill: Option<String>,
    pub text_color: Option<String>,
    pub line: Option<String>,
    pub font_size: Option<f32>,
    pub from: Option<Target>,
    pub to: Option<Target>,
    pub label: Option<String>,
    pub from_label: Option<String>,
    pub to_label: Option<String>,
    pub from_head: Option<String>,
    pub to_head: Option<String>,
    pub relation: Option<String>,
    pub route: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draw {
    #[serde(default)]
    pub shapes: Vec<Fields>,
    #[serde(default)]
    pub connections: Vec<Fields>,
    pub direction: Option<String>,
    pub page: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Update {
    pub changes: Vec<Fields>,
    pub page: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delete {
    pub ids: Vec<Id>,
    pub page: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tidy {
    pub direction: String,
    pub ids: Option<Vec<Id>>,
    pub page: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddPage {
    pub name: Option<String>,
}

/// Cari pilihan dari namanya di kode atau di layar, tanpa membedakan huruf besar.
pub fn pick<T: Copy + Debug>(all: &[T], label: fn(T) -> &'static str, name: &str) -> Result<T, String> {
    let name = name.trim();
    let is = |v: &&T| format!("{v:?}").eq_ignore_ascii_case(name) || label(**v).eq_ignore_ascii_case(name);
    all.iter().find(is).copied().ok_or_else(|| {
        if all.len() > 20 {
            format!("\"{name}\" is not known. Use list_shapes to see the names.")
        } else {
            format!("\"{name}\" is not one of {all:?}.")
        }
    })
}
