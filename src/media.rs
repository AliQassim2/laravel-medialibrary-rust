use crate::{Error, Result};
use laravel::model::{Model, model};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// A polymorphic media owner. Construct from a persisted framework model with `from_model`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelRef {
    pub kind: String,
    pub id: ModelKey,
}

impl ModelRef {
    pub fn new(kind: impl Into<String>, id: impl Into<ModelKey>) -> Self {
        Self {
            kind: kind.into(),
            id: id.into(),
        }
    }

    pub fn from_model<M: Model>(model: &M) -> Result<Self> {
        let key = serde_json::to_value(M::META.key.get(model))?;
        Ok(Self::new(
            M::META.morph,
            serde_json::from_value::<ModelKey>(key)?,
        ))
    }

    pub(crate) fn stored_key(&self) -> Result<String> {
        Ok(serde_json::to_string(&self.id)?)
    }
}

/// Keep integer and string keys distinct in polymorphic associations.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ModelKey {
    Integer(i64),
    String(String),
}
impl From<i64> for ModelKey {
    fn from(id: i64) -> Self {
        Self::Integer(id)
    }
}
impl From<String> for ModelKey {
    fn from(id: String) -> Self {
        Self::String(id)
    }
}
impl From<&str> for ModelKey {
    fn from(id: &str) -> Self {
        Self::String(id.into())
    }
}

/// The framework ORM model behind the media repository.
#[model(table = "media")]
pub struct MediaRecord {
    pub id: i64,
    pub owner_kind: String,
    pub owner_id: String,
    pub collection_name: String,
    pub revision: i64,
    pub data: Media,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ResponsiveImage {
    pub path: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, laravel::db::Json)]
pub struct Media {
    pub id: i64,
    #[serde(default)]
    pub revision: i64,
    pub uuid: uuid::Uuid,
    pub owner: ModelRef,
    pub collection_name: String,
    pub name: String,
    pub file_name: String,
    pub mime_type: String,
    pub disk: String,
    pub conversions_disk: String,
    pub size: u64,
    pub order_column: i64,
    pub custom_properties: Value,
    pub manipulations: BTreeMap<String, Vec<crate::Manipulation>>,
    /// Stored paths are persisted, so changing a path strategy cannot orphan old files.
    pub original_path: String,
    pub generated_conversions: BTreeMap<String, String>,
    pub responsive_images: BTreeMap<String, Vec<ResponsiveImage>>,
    pub placeholders: BTreeMap<String, String>,
    pub created_at: u64,
    pub updated_at: u64,
    #[serde(flatten)]
    pub attributes: serde_json::Map<String, Value>,
}

impl Media {
    pub fn get_custom_property(&self, key: &str) -> Option<&Value> {
        key.split('.')
            .try_fold(&self.custom_properties, |value, part| value.get(part))
    }
    pub fn has_custom_property(&self, key: &str) -> bool {
        self.get_custom_property(key).is_some()
    }
    pub fn set_custom_property(&mut self, key: &str, value: Value) -> Result<()> {
        let parts: Vec<_> = key.split('.').collect();
        if parts.iter().any(|part| part.is_empty()) {
            return Err(Error::Invalid("empty property segment".into()));
        }
        let mut current = &mut self.custom_properties;
        for part in &parts[..parts.len() - 1] {
            if !current.is_object() {
                *current = Value::Object(Default::default());
            }
            current = current
                .as_object_mut()
                .unwrap()
                .entry(*part)
                .or_insert_with(|| Value::Object(Default::default()));
        }
        if !current.is_object() {
            *current = Value::Object(Default::default());
        }
        current
            .as_object_mut()
            .unwrap()
            .insert(parts[parts.len() - 1].into(), value);
        Ok(())
    }
    pub fn forget_custom_property(&mut self, key: &str) {
        let mut parts: Vec<_> = key.split('.').collect();
        let Some(last) = parts.pop() else {
            return;
        };
        let Some(parent) = parts
            .into_iter()
            .try_fold(&mut self.custom_properties, |value, part| {
                value.get_mut(part)
            })
        else {
            return;
        };
        if let Some(object) = parent.as_object_mut() {
            object.remove(last);
        }
    }
    pub fn has_generated_conversion(&self, conversion: &str) -> bool {
        self.generated_conversions.contains_key(conversion)
    }
    pub fn human_readable_size(&self) -> String {
        if self.size < 1024 {
            format!("{} B", self.size)
        } else if self.size < 1024 * 1024 {
            format!("{:.2} KB", self.size as f64 / 1024.)
        } else {
            format!("{:.2} MB", self.size as f64 / 1_048_576.)
        }
    }
}

#[derive(Debug)]
pub struct Download {
    pub file_name: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
}
