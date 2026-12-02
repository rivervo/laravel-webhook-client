//! `add_attachments_to_webhook_calls_table`: adds the `attachments` column to a `webhook_calls`
//! table created before the column existed. A new table already has it, so this does nothing.

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_column("webhook_calls", "attachments").await? {
        return Ok(());
    }

    tx.schema()
        .alter("webhook_calls", |table| {
            table.json("attachments").nullable().after("payload");
        })
        .await
}
