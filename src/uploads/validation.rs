use crate::{Error, Media, Result};
use std::ops::RangeInclusive;

/// Server-side rules inspect stored metadata, including when attaching an existing item.
/// Sizes are bytes. Empty type/extension lists allow any value permitted by core media policy.
#[derive(Debug, Clone)]
pub struct UploadRules {
    pub items: RangeInclusive<usize>,
    pub item_bytes: RangeInclusive<u64>,
    pub total_bytes: RangeInclusive<u64>,
    pub mime_types: Vec<String>,
    pub extensions: Vec<String>,
    pub width: Option<RangeInclusive<u32>>,
    pub height: Option<RangeInclusive<u32>>,
}
impl Default for UploadRules {
    fn default() -> Self {
        Self {
            items: 0..=100,
            item_bytes: 1..=10 * 1024 * 1024,
            total_bytes: 0..=100 * 1024 * 1024,
            mime_types: [
                "image/jpeg",
                "image/png",
                "image/gif",
                "image/webp",
                "application/pdf",
                "text/plain",
            ]
            .map(str::to_owned)
            .to_vec(),
            extensions: ["jpg", "jpeg", "png", "gif", "webp", "pdf", "txt"]
                .map(str::to_owned)
                .to_vec(),
            width: None,
            height: None,
        }
    }
}
impl UploadRules {
    pub(crate) fn validate_file(&self, name: &str, mime: &str, size: u64) -> Result<()> {
        let extension = name
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_ascii_lowercase())
            .unwrap_or_default();
        if !self.item_bytes.contains(&size)
            || (!self.mime_types.is_empty()
                && !self.mime_types.iter().any(|allowed| allowed == mime))
            || (!self.extensions.is_empty() && !self.extensions.contains(&extension))
        {
            return Err(Error::Rejected(
                "file type, extension or size is not allowed".into(),
            ));
        }
        Ok(())
    }
    pub(crate) fn validate_dimensions(&self, width: u32, height: u32) -> Result<()> {
        if self
            .width
            .as_ref()
            .is_some_and(|range| !range.contains(&width))
            || self
                .height
                .as_ref()
                .is_some_and(|range| !range.contains(&height))
        {
            return Err(Error::Rejected(
                "image dimensions are outside the allowed range".into(),
            ));
        }
        Ok(())
    }
    pub(crate) fn validate_group<'a>(&self, media: impl Iterator<Item = &'a Media>) -> Result<()> {
        let (mut count, mut bytes) = (0, 0u64);
        for item in media {
            count += 1;
            bytes = bytes
                .checked_add(item.size)
                .ok_or_else(|| Error::Rejected("total size overflow".into()))?;
        }
        if !self.items.contains(&count) || !self.total_bytes.contains(&bytes) {
            return Err(Error::Rejected(
                "collection item count or total size is outside the allowed range".into(),
            ));
        }
        Ok(())
    }
}
