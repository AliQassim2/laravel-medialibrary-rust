use crate::{Conversion, Media, ModelRef};

#[derive(Clone, laravel::event::Event)]
pub struct MediaEvent {
    pub name: String,
    pub media: Media,
}

#[derive(Clone, laravel::event::Event)]
pub struct ConversionWillStart {
    pub media: Media,
    pub conversion: Conversion,
}

#[derive(Clone, laravel::event::Event)]
pub struct ConversionCompleted {
    pub media: Media,
    pub conversion: Conversion,
    pub path: String,
}

#[derive(Clone, laravel::event::Event)]
pub struct CollectionCleared {
    pub owner: ModelRef,
    pub collection: String,
    pub excluded: Vec<i64>,
}
