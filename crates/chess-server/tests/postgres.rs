#![cfg(feature = "postgres-spike")]

use sqlx::{Connection, PgConnection};

#[tokio::test]
#[ignore = "requires a disposable PostgreSQL database"]
async fn commit_and_rollback() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("CHESSRUST_TEST_DATABASE_URL")?;
    let mut connection = PgConnection::connect(&url).await?;
    sqlx::query("CREATE TEMP TABLE bootstrap (id INTEGER PRIMARY KEY)")
        .execute(&mut connection)
        .await?;
    let mut committed = connection.begin().await?;
    sqlx::query("INSERT INTO bootstrap VALUES (1)")
        .execute(&mut *committed)
        .await?;
    committed.commit().await?;

    let mut reverted = connection.begin().await?;
    sqlx::query("INSERT INTO bootstrap VALUES (2)")
        .execute(&mut *reverted)
        .await?;
    reverted.rollback().await?;

    let rows: Vec<i32> = sqlx::query_scalar("SELECT id FROM bootstrap ORDER BY id")
        .fetch_all(&mut connection)
        .await?;
    assert_eq!(rows, [1]);
    Ok(())
}
