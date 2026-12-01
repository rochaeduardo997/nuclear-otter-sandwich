use nuclear_otter_sandwich::infra::diesel::db::DbPool;
use nuclear_otter_sandwich::infra::diesel::repositories::SqlProjectRepository;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let database_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| {
        "sqlite://nuclear-otter-sandwich.db".to_string()
    });

    let pool = DbPool::connect(&database_url).await?;
    pool.migrate().await?;
    let _project_repo = SqlProjectRepository::new(pool);

    println!("database ready ({database_url})");
    Ok(())
}
