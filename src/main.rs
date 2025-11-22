mod conversation;
mod handlers;
mod openai_types;
mod proxy;

use crate::handlers::{chat_completions, health_check, list_models, AppState};
use crate::proxy::OpenAIProxy;
use axum::{
    extract::Request,
    http::StatusCode,
    middleware,
    middleware::Next,
    response::Response,
    routing::{get, post},
    Router,
};
use jsonwebtoken::{decode, Algorithm, DecodingKey, Validation};
use serde::{Deserialize, Serialize};
use std::env;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Claims {
    sub: String,   // Subject (user ID)
    email: String, // User email
    exp: usize,    // Expiration time
    iat: usize,    // Issued at
    iss: String,   // Issuer
}

fn validate_jwt(token: &str) -> Result<Claims, jsonwebtoken::errors::Error> {
    let secret = std::env::var("JWT_SECRET").expect("JWT_SECRET must be set");

    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&["Matt"]); // Optional: validate issuer
    validation.validate_exp = true; // Check expiration

    let token_data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )?;

    Ok(token_data.claims)
}

async fn jwt_auth_middleware(mut request: Request, next: Next) -> Result<Response, StatusCode> {
    // Extract Authorization header
    let auth_header = request
        .headers()
        .get("Authorization")
        .and_then(|h| h.to_str().ok())
        .ok_or(StatusCode::UNAUTHORIZED)?;

    // Parse "Bearer <token>"
    let token = auth_header
        .strip_prefix("Bearer ")
        .ok_or(StatusCode::UNAUTHORIZED)?;

    // Validate JWT (see validation section below)
    let claims = validate_jwt(token).map_err(|e| {
        println!("JWT Error: {}", e);
        StatusCode::UNAUTHORIZED
    })?;

    // Store claims in request extensions for handlers to access
    request.extensions_mut().insert(claims);

    Ok(next.run(request).await)
}

#[tokio::main]
async fn main() {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "cntx=debug,tower_http=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    // Get configuration from environment
    let openai_api_key =
        env::var("OPENAI_API_KEY").expect("OPENAI_API_KEY environment variable must be set");

    let host = env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
    let port = env::var("PORT").unwrap_or_else(|_| "3000".to_string());
    let addr = format!("{}:{}", host, port);

    // Create proxy client
    let proxy = OpenAIProxy::new(openai_api_key);

    // Create shared application state
    let state = Arc::new(AppState { proxy });

    // Configure CORS
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    // Build the router
    let app = Router::new()
        // OpenAI-compatible endpoints
        .route("/v1/chat/completions", post(chat_completions))
        .route("/chat/completions", post(chat_completions))
        .route("/v1/models", get(list_models))
        .route("/models", get(list_models))
        .layer(middleware::from_fn(jwt_auth_middleware)) // Apply to all routes
        // Health check
        .route("/health", get(health_check))
        // Add state, CORS, and tracing
        .with_state(state)
        .layer(cors)
        .layer(TraceLayer::new_for_http());

    info!("Starting cntx OpenAI-compatible proxy server on {}", addr);
    info!("Endpoints:");
    info!("  POST /v1/chat/completions - Chat completions (streaming and non-streaming)");
    info!("  GET  /v1/models - List available models");
    info!("  GET  /health - Health check");

    // Start the server
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("Failed to bind to address");

    axum::serve(listener, app)
        .await
        .expect("Failed to start server");
}
