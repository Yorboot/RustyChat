mod structs;
mod database;

use argon2::password_hash::{rand_core::OsRng, PasswordHasher, SaltString};
use argon2::{Argon2};
use axum::{extract::State, http::StatusCode, response::IntoResponse, Json, Router, http};
use axum::routing::get;
use serde_json::json;
use sqlx::{MySqlPool, Row};
use structs::Adress::Address;
use structs::login_incoming::LoginIncoming;
const DATABASE_URL:&str = "mysql://root:password@localhost:3306/rustychat";
#[tokio::main]
async fn main(){
    //address struct to hold ip and port
    let address = Address{
        ip: "127.0.0.1".into(),
        port: 3000,
    };
    //initialize the database connection POOL
    let pool = database::create_pool(DATABASE_URL).await.unwrap();
    //build main route
    let app = Router::new().route("/", get(root));
    let listen_address = format!("{}:{}", address.ip, address.port);
    //start the actual api listener on port 3000 and local ip
    let listener = tokio::net::TcpListener::bind(&listen_address)
        .await
        .unwrap();
    println!("Server listening on http://{}:{}", address.ip, &address.port.to_string());
    //serve the api
    axum::serve(listener, app).await.unwrap();
}
async fn root() -> impl IntoResponse {
    Json(json!({
        "message": "Hello, World!"
    }))
}
type ApiError = (StatusCode, Json<serde_json::Value>);

fn err(status: StatusCode, msg: &str) -> ApiError {
    (status, Json(json!({ "error": msg })))
}

// Generate once with Argon2::default().hash_password(b"dummy", &salt)
// and paste in the result. Used to equalize timing for unknown users.
const DUMMY_HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$...";
pub async fn login(State(pool): State<MySqlPool>, Json(body): Json<LoginIncoming>, ) -> Result<impl IntoResponse, ApiError> {
    let row = sqlx::query("SELECT id, password_hash FROM users WHERE username = ?")
        .bind(&body.username)
        .fetch_optional(&pool)
        .await
        .map_err(|e| {
            eprintln!("database error: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Internal error")
        })?;

    let (user_id, stored_hash): (Option<i64>, String) = match row {
        Some(r) => (Some(r.get("id")), r.get("password_hash")),
        None => (None, DUMMY_HASH.to_string()),
    };

    let parsed = password_hash::phc::PasswordHash::new(&stored_hash)
        .map_err(|_| err(StatusCode::INTERNAL_SERVER_ERROR, "Internal error"))?;

    let valid = Argon2::default()
        .verify_password(body.password.as_bytes(), &parsed)
        .is_ok();

    if user_id.is_none() || !valid {
        return Err(err(StatusCode::UNAUTHORIZED, "Invalid username or password"));
    }

    // TODO: issue a session token / JWT here and return it
    Ok((StatusCode::OK, Json(json!({ "message": "Login successful" }))))
}
pub async fn register(State(pool): State<MySqlPool>, Json(body): Json<LoginIncoming>) -> Result<impl IntoResponse, ApiError> {
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)?
        .to_string();
    let password_hash = Argon2::default()
        .hash_password(body.password.as_bytes(), &password_hash::SaltString::generate(&mut rand::thread_rng()))
        .map_err(|_| err(StatusCode::INTERNAL_SERVER_ERROR, "Internal error"))?
        .to_string();

    sqlx::query("INSERT INTO users (username, password_hash) VALUES (?, ?)")
        .bind(&body.username)
        .bind(&password_hash)
        .execute(&pool)
        .await
        .map_err(|e| {
            eprintln!("database error: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Internal error")
        })?;

    Ok((StatusCode::CREATED, Json(json!({ "message": "User registered successfully" }))))
}