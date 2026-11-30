use laravel::db::AnyTransaction;

// Application-owned tables, matching the real database queue driver, not package substitutes.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema().create("articles", |table| {
        table.id();
        table.string("title");
    }).await?;
    tx.schema().create("jobs", |table| {
        table.id();
        table.string("queue");
        table.text("payload");
        table.integer("attempts").default(0);
        table.timestamp("reserved_at").nullable();
        table.timestamp("available_at");
        table.timestamp("created_at");
    }).await?;
    tx.schema().create("failed_jobs", |table| {
        table.id();
        table.string("job_id").unique();
        table.string("connection");
        table.string("queue");
        table.text("payload");
        table.text("error");
        table.timestamp("failed_at");
    }).await
}
