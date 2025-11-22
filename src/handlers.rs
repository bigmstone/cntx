use crate::openai_types::{ChatCompletionRequest, ErrorDetail, ErrorResponse};
use crate::proxy::OpenAIProxy;
use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response, Sse},
    Json,
};
use sha2::{Digest, Sha256};
use std::convert::Infallible;
use std::sync::Arc;
use tokio_stream::StreamExt;
use tracing::{debug, error, info};

/// Application state shared across handlers
#[derive(Clone)]
pub struct AppState {
    pub proxy: OpenAIProxy,
}

/// Handler for chat completions endpoint
pub async fn chat_completions(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ChatCompletionRequest>,
) -> Response {
    info!(
        "Received chat completion request for model: {}",
        request.model
    );

    if request.messages.len() < 2 {
        error!("Invalid request: fewer than 2 messages provided");
        return (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: ErrorDetail {
                    message: "At least 2 messages are required".to_string(),
                    error_type: "invalid_request_error".to_string(),
                    param: Some("messages".to_string()),
                    code: None,
                },
            }),
        )
            .into_response();
    }

    let message_id = format!(
        "{:x}",
        Sha256::digest(format!("{:?}", &request.messages[0..2]).as_bytes())
    );

    debug!("Generated message ID: {}", message_id);

    // Check if streaming is requested
    let is_streaming = request.stream.unwrap_or(false);

    debug!("Request: {:#?}", request);

    if is_streaming {
        handle_streaming_completion(state, request).await
    } else {
        handle_non_streaming_completion(state, request).await
    }
}

/// Handle non-streaming chat completion
async fn handle_non_streaming_completion(
    state: Arc<AppState>,
    request: ChatCompletionRequest,
) -> Response {
    // TODO: This is where we'll add context window modification logic
    // For now, we just pass through the request

    match state.proxy.chat_completion(request).await {
        Ok(response) => {
            info!("Successfully proxied chat completion");
            Json(response).into_response()
        }
        Err(e) => {
            error!("Failed to proxy chat completion: {}", e);
            let error_response = ErrorResponse {
                error: ErrorDetail {
                    message: e.to_string(),
                    error_type: "proxy_error".to_string(),
                    param: None,
                    code: None,
                },
            };
            (StatusCode::INTERNAL_SERVER_ERROR, Json(error_response)).into_response()
        }
    }
}

/// Handle streaming chat completion
async fn handle_streaming_completion(
    state: Arc<AppState>,
    request: ChatCompletionRequest,
) -> Response {
    // TODO: This is where we'll add context window modification logic for streaming
    // For now, we just pass through the request

    match state.proxy.chat_completion_stream(request).await {
        Ok(stream) => {
            info!("Successfully started streaming chat completion");

            // The proxy returns raw SSE-formatted strings (with "data: " prefix)
            // We need to pass them through as-is
            let sse_stream = stream.filter_map(|result| match result {
                Ok(sse_line) => {
                    // SSE line already includes "data: " prefix and proper formatting
                    // We just need to extract the data portion for axum's SSE
                    if let Some(data) = sse_line.strip_prefix("data: ") {
                        let data = data.trim();
                        Some(Ok::<_, Infallible>(
                            axum::response::sse::Event::default().data(data),
                        ))
                    } else {
                        // Skip malformed lines
                        None
                    }
                }
                Err(e) => {
                    error!("Stream error: {}", e);
                    // Return an error event
                    Some(Ok(axum::response::sse::Event::default()
                        .data(format!("{{\"error\": \"{}\"}}", e))))
                }
            });

            Sse::new(sse_stream).into_response()
        }
        Err(e) => {
            error!("Failed to start streaming chat completion: {}", e);
            let error_response = ErrorResponse {
                error: ErrorDetail {
                    message: e.to_string(),
                    error_type: "proxy_error".to_string(),
                    param: None,
                    code: None,
                },
            };
            (StatusCode::INTERNAL_SERVER_ERROR, Json(error_response)).into_response()
        }
    }
}

/// Health check endpoint
pub async fn health_check() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "healthy",
        "service": "cntx-openai-proxy"
    }))
}

/// Models endpoint (basic implementation)
pub async fn list_models() -> impl IntoResponse {
    Json(serde_json::json!({
        "object": "list",
        "data": [
            {
                "id": "gpt-4",
                "object": "model",
                "created": 1687882411,
                "owned_by": "openai"
            },
            {
                "id": "gpt-4-turbo-preview",
                "object": "model",
                "created": 1706037612,
                "owned_by": "openai"
            },
            {
                "id": "gpt-3.5-turbo",
                "object": "model",
                "created": 1677610602,
                "owned_by": "openai"
            }
        ]
    }))
}
