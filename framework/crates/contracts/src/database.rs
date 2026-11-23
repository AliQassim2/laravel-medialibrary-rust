use crate::{Error, Event, Events, Result};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::marker::PhantomData;

pub type Attributes = Map<String, Value>;

#[derive(Debug, Clone, Copy)]
pub enum ColumnType {
    Text,
    Integer,
    Boolean,
    Json,
}

#[derive(Debug, Clone)]
pub struct Column {
    pub name: String,
    pub kind: ColumnType,
    pub nullable: bool,
}

#[derive(Debug, Clone)]
pub struct Table {
    pub name: String,
    /// An integer, auto-generated `id` is implicit.
    pub columns: Vec<Column>,
    pub unique: Vec<Vec<String>>,
}

pub trait Migration {
    fn name(&self) -> &'static str;
    fn up(&self, database: &mut dyn Database) -> Result<()>;
}

#[derive(Debug, Clone, Default)]
pub struct Query {
    pub equals: Attributes,
    pub limit: Option<u32>,
    pub offset: u32,
    pub after_id: Option<i64>,
}

/// Minimal relational operations. Results are ordered by integer id ascending.
pub trait Database {
    fn create_table(&mut self, table: &Table) -> Result<()>;
    fn insert(&mut self, table: &str, attributes: &Attributes) -> Result<i64>;
    fn find(&self, table: &str, id: i64) -> Result<Option<Attributes>>;
    fn query(&self, table: &str, query: &Query) -> Result<Vec<Attributes>>;
    fn update(&mut self, table: &str, id: i64, attributes: &Attributes) -> Result<()>;
    fn compare_and_swap(
        &mut self,
        table: &str,
        id: i64,
        expected: &Attributes,
        attributes: &Attributes,
    ) -> Result<bool> {
        let mut changed = false;
        self.transaction(&mut |database| {
            if let Some(row) = database.find(table, id)?
                && expected
                    .iter()
                    .all(|(key, value)| row.get(key) == Some(value))
            {
                database.update(table, id, attributes)?;
                changed = true;
            }
            Ok(())
        })?;
        Ok(changed)
    }
    fn delete(&mut self, table: &str, id: i64) -> Result<()>;
    fn in_transaction(&self) -> bool {
        false
    }
    fn transaction(&mut self, work: &mut dyn FnMut(&mut dyn Database) -> Result<()>) -> Result<()>;
    /// Apply each unapplied migration atomically, including its journal entry.
    fn migrate(&mut self, migrations: &[&dyn Migration]) -> Result<()>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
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
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, serde::Deserialize)]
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

/// Serialize models as objects. The `id` field must be `Option<i64>`.
pub trait Model: Serialize + DeserializeOwned {
    const TABLE: &'static str;
    fn id(&self) -> Option<i64>;
    fn set_id(&mut self, id: i64);
    fn reference(&self) -> Result<ModelRef> {
        Ok(ModelRef::new(
            Self::TABLE,
            self.id()
                .ok_or_else(|| Error::Invalid("model is not persisted".into()))?,
        ))
    }
    fn observers() -> Vec<Box<dyn ModelObserver>> {
        Vec::new()
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Deletion {
    pub soft: bool,
    pub preserve_related: bool,
}

/// Observers participate in the model transaction; external effects belong in an outbox.
pub trait ModelObserver {
    fn saved(
        &self,
        _database: &mut dyn Database,
        _owner: &ModelRef,
        _attributes: &Value,
    ) -> Result<()> {
        Ok(())
    }
    fn deleted(
        &self,
        _database: &mut dyn Database,
        _owner: &ModelRef,
        _deletion: Deletion,
    ) -> Result<()> {
        Ok(())
    }
}

/// Explicit persistence in place of PHP inheritance, traits, and magic properties.
pub struct Models<'a, M> {
    database: &'a mut dyn Database,
    events: &'a dyn Events,
    model: PhantomData<M>,
}

impl<'a, M: Model> Models<'a, M> {
    pub fn new(database: &'a mut dyn Database, events: &'a dyn Events) -> Self {
        Self {
            database,
            events,
            model: PhantomData,
        }
    }

    pub fn save(&mut self, model: &mut M) -> Result<()> {
        let original = serde_json::to_value(&*model)?;
        let Value::Object(mut attributes) = original.clone() else {
            return Err(Error::Invalid("models must serialize as objects".into()));
        };
        attributes.remove("id");
        let previous_id = model.id();
        let result = self.database.transaction(&mut |database| {
            match previous_id {
                Some(id) => database.update(M::TABLE, id, &attributes)?,
                None => model.set_id(database.insert(M::TABLE, &attributes)?),
            }
            let owner = model.reference()?;
            for observer in M::observers() {
                observer.saved(database, &owner, &serde_json::to_value(&*model)?)?;
            }
            Ok(())
        });
        if let Err(error) = result {
            *model = serde_json::from_value(original)?;
            return Err(error);
        }
        let action = if previous_id.is_some() {
            "updated"
        } else {
            "created"
        };
        self.events.dispatch(&Event {
            name: format!("model.{}.{}", M::TABLE, action),
            payload: serde_json::to_value(&*model)?,
        })
    }

    pub fn find(&self, id: i64) -> Result<Option<M>> {
        self.database
            .find(M::TABLE, id)?
            .map(|attributes| {
                serde_json::from_value(Value::Object(attributes)).map_err(Error::from)
            })
            .transpose()
    }

    pub fn query(&self, query: &Query) -> Result<Vec<M>> {
        self.database
            .query(M::TABLE, query)?
            .into_iter()
            .map(|attributes| Ok(serde_json::from_value(Value::Object(attributes))?))
            .collect()
    }

    pub fn delete(&mut self, model: &M) -> Result<()> {
        self.delete_with(model, Deletion::default())
    }
    pub fn delete_with(&mut self, model: &M, deletion: Deletion) -> Result<()> {
        if deletion.soft {
            return Err(Error::Invalid(
                "use soft_delete with the model's timestamp field".into(),
            ));
        }
        let id = model
            .id()
            .ok_or_else(|| Error::Invalid("model is not persisted".into()))?;
        self.database.transaction(&mut |database| {
            let owner = model.reference()?;
            for observer in M::observers() {
                observer.deleted(database, &owner, deletion)?;
            }
            database.delete(M::TABLE, id)
        })?;
        self.events.dispatch(&Event {
            name: format!("model.{}.deleted", M::TABLE),
            payload: serde_json::to_value(model)?,
        })
    }
    /// Set a serialized nullable timestamp field without deleting related records.
    pub fn soft_delete(&mut self, model: &mut M, field: &str, timestamp: i64) -> Result<()> {
        let mut value = serde_json::to_value(&*model)?;
        let attributes = value
            .as_object_mut()
            .ok_or_else(|| Error::Invalid("models must serialize as objects".into()))?;
        if !attributes.contains_key(field) || field == "id" {
            return Err(Error::Invalid("unknown soft deletion field".into()));
        }
        attributes.insert(field.into(), timestamp.into());
        let mut updated = serde_json::from_value(value)?;
        self.save(&mut updated)?;
        *model = updated;
        Ok(())
    }
}
