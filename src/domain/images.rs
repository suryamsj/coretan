//! Isi gambar yang ditanam di dokumen.
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Isi file gambar apa adanya. Di JSON ditulis base64.
#[derive(Clone, PartialEq, Eq)]
pub struct Blob(pub Vec<u8>);

impl std::fmt::Debug for Blob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Blob({} bytes)", self.0.len())
    }
}

/// `Arc` supaya riwayat undo nggak ikut menggandakan isi gambar.
pub type Images = BTreeMap<String, Arc<Blob>>;

pub mod as_base64 {
    use super::*;

    pub fn serialize<S: Serializer>(v: &Images, s: S) -> Result<S::Ok, S::Error> {
        v.iter().map(|(k, b)| (k, B64.encode(&b.0))).collect::<BTreeMap<_, _>>().serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Images, D::Error> {
        BTreeMap::<String, String>::deserialize(d)?
            .into_iter()
            .map(|(k, v)| Ok((k, Arc::new(Blob(B64.decode(v).map_err(serde::de::Error::custom)?)))))
            .collect()
    }
}

/// Nama stabil dari isi (FNV-1a), jadi gambar yang sama cuma disimpan sekali.
pub fn insert(images: &mut Images, blob: Blob) -> String {
    let hash =
        blob.0.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3));
    let mut key = format!("{hash:016x}-{}", blob.0.len());
    while images.get(&key).is_some_and(|b| **b != blob) {
        key.push('x');
    }
    images.entry(key.clone()).or_insert_with(|| Arc::new(blob));
    key
}
