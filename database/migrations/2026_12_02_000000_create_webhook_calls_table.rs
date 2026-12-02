//! `create_webhook_calls_table`: the table that stores every received webhook call.

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("webhook_calls", |table| {
            table.big_increments("id");

            table.string("name");
            table.string("url").length(512);
            table.json("headers").nullable();
            table.json("payload").nullable();
            table.json("attachments").nullable();
            table.text("exception").nullable();

            table.timestamps();
        })
        .await
}
