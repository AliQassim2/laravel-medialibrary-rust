use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema().create("temporary_uploads", |table| {
        table.id();
        table.string("session_id");
        table.string("uuid").nullable().unique();
        table.big_integer("media_id").nullable();
        table.big_integer("uploaded_at");
        table.index(["uploaded_at"]);
    }).await
}
