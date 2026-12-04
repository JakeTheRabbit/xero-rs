use std::net::SocketAddr;
use std::path::PathBuf;
use xero_rs::db::AppState;
use xero_rs::routes::build_router;
use xero_rs::seed::seed_if_empty;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "xero_rs=info,tower_http=info".into()),
        )
        .init();

    let mut host = std::env::var("XERO_HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let mut port: u16 = std::env::var("XERO_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8080);
    let mut db_path = std::env::var("XERO_DB").unwrap_or_else(|_| "data/xero_local.db".into());
    let mut files_dir = PathBuf::from(std::env::var("XERO_FILES").unwrap_or_else(|_| "data/files".into()));

    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--host" if i + 1 < args.len() => {
                host = args[i + 1].clone();
                i += 2;
            }
            "--port" if i + 1 < args.len() => {
                if let Ok(p) = args[i + 1].parse() {
                    port = p;
                }
                i += 2;
            }
            "--db" if i + 1 < args.len() => {
                db_path = args[i + 1].clone();
                i += 2;
            }
            "--files" if i + 1 < args.len() => {
                files_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            _ => i += 1,
        }
    }

    let state = AppState::new(&db_path, files_dir).expect("Failed to initialize SQLite state");
    {
        let conn = state.db.lock().unwrap();
        seed_if_empty(&conn).expect("Failed to seed Demo Company (NZ)");
    }

    let app = build_router(state);
    let addr: SocketAddr = format!("{host}:{port}").parse().expect("Invalid bind address");

    println!();
    println!("  ============================================================");
    println!("   xero-rs  |  Locally Hosted Xero Accounting Engine (Rust)");
    println!("  ============================================================");
    println!("   Web UI:        http://{addr}/");
    println!("   Internal API:  http://{addr}/api/dashboard");
    println!("   Xero OpenAPI:  http://{addr}/api.xro/2.0/Organisation");
    println!("   Database:      {db_path}");
    println!("  ============================================================");
    println!();

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind TCP listener");
    axum::serve(listener, app).await.expect("Server error");
}
