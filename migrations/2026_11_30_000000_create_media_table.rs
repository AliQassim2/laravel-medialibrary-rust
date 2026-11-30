use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema().create("media", |table| {
        table.id();
        table.string("owner_kind");
        table.string("owner_id");
        table.string("collection_name");
        table.big_integer("revision");
        table.json("data");
        table.index(["owner_kind", "owner_id", "collection_name"]);
    }).await
}
