use laravel::{
    db::Builder,
    model::{Column, Model, model},
};

#[model(table = "temporary_uploads")]
pub struct TemporaryUpload {
    pub id: i64,
    pub session_id: String,
    pub uuid: Option<String>,
    pub media_id: Option<i64>,
    pub uploaded_at: i64,
}

/// Map an application's native model onto the temporary upload fields. Extra columns use
/// native defaults or creating hooks, exactly as with a custom media model.
pub trait TemporaryUploadModel: Model<Key = i64> {
    const SESSION: Column<Self, String>;
    const UUID: Column<Self, Option<String>>;
    const MEDIA_ID: Column<Self, Option<i64>>;
    const CREATED_AT: Column<Self, i64>;
    fn upload_query() -> Builder<Self>;
}

impl TemporaryUploadModel for TemporaryUpload {
    const SESSION: Column<Self, String> = Self::session_id;
    const UUID: Column<Self, Option<String>> = Self::uuid;
    const MEDIA_ID: Column<Self, Option<i64>> = Self::media_id;
    const CREATED_AT: Column<Self, i64> = Self::uploaded_at;
    fn upload_query() -> Builder<Self> {
        Self::query()
    }
}
