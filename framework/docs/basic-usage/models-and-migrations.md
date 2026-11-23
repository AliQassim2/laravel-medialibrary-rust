---
title: Models and migrations
weight: 3
---

`Database` is the persistence seam. `SqliteDatabase::memory` uses real SQLite in memory; `open` persists to a local file. Tables have an implicit auto-incrementing integer `id`, typed nullable/non-nullable columns, and optional composite unique constraints. Migrations have names and forward-only `up` methods. Each migration and its journal entry commit together; an error rolls both back. Reapplying a journaled name skips it. Do not change a migration after applying it; checksums and schema-drift detection are not implemented.

```rust
use serde::{Serialize, Deserialize};
use spatie_laravel_contracts::{Result, database::{Column, ColumnType, Database, Migration, Model, Models, Table}};
use spatie_laravel_standin::{adapters::LocalEvents, database::SqliteDatabase};

struct CreateNotes;
impl Migration for CreateNotes {
    fn name(&self) -> &'static str { "001_create_notes" }
    fn up(&self, database: &mut dyn Database) -> Result<()> {
        database.create_table(&Table {
            name: "notes".into(),
            columns: vec![Column { name: "title".into(), kind: ColumnType::Text, nullable: false }],
            unique: vec![],
        })
    }
}
#[derive(Serialize, Deserialize)]
struct Note { id: Option<i64>, title: String }
impl Model for Note {
    const TABLE: &'static str = "notes";
    fn id(&self) -> Option<i64> { self.id }
    fn set_id(&mut self, id: i64) { self.id = Some(id); }
}
let mut database = SqliteDatabase::memory()?;
database.migrate(&[&CreateNotes])?;
let events = LocalEvents::default();
let mut notes = Models::<Note>::new(&mut database, &events);
let mut note = Note { id: None, title: "First note".into() };
notes.save(&mut note)?;
assert_eq!(notes.find(note.id.unwrap())?.unwrap().title, "First note");
# Ok::<(), spatie_laravel_contracts::Error>(())
```

`Models` serializes an object and manages its `Option<i64>` id. `save` inserts new models or updates existing ones; `find`, `query`, and `delete` are explicit. Queries combine equality predicates with AND, use ascending id order, and support a limit and offset. Nullable filters match SQL null. Values are bound parameters. Invalid identifiers, unknown columns, wrong types, missing required columns, and unique violations return errors.

Use `ModelRef::new(kind, key)` in a JSON column for an explicit polymorphic reference. `ModelKey` preserves integer and string keys as different types. Override `Model::reference` to expose a UUID key or morph alias instead of the repository's integer internal row ID. Use another table and a composite unique constraint for a pivot. The application resolves references through repositories. Automatic relationship loading, joins, referential checks on polymorphic references, casts beyond Serde, automatic timestamps, dirty tracking, and global scopes are not implemented.

Register `ModelObserver` implementations in `Model::observers` once. Saved/deleted hooks execute within the repository's transaction and can write dependent records or `DatabaseQueue` outbox jobs. `soft_delete` persists a supplied timestamp column and notifies observers with `Deletion::soft`; `delete_with` can request preservation of related data. Package observers decide their own cleanup policy.

Successful writes also dispatch `model.<table>.created`, `.updated`, or `.deleted` with the serialized model. These general notifications are immediate and synchronous, not an outbox. A listener error occurs **after the repository write**; without an outer transaction the write remains. Within an outer transaction, database changes can roll back on an error, but listener side effects do not. Do not treat these notifications as after-commit events. Use transactional observers and outbox jobs for durable external effects. Transaction closures must not retain model IDs from rolled-back inserts. SQLite supports nested savepoints.
