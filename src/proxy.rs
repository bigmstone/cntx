use crate::openai_types::{ChatCompletionRequest, ChatCompletionResponse};
use anyhow::{Context, Result};
use futures::{stream, Stream, StreamExt as FuturesStreamExt};
use reqwest::Client;
use std::pin::Pin;

/// OpenAI proxy client for forwarding requests
#[derive(Clone)]
pub struct OpenAIProxy {
    client: Client,
    api_key: String,
    base_url: String,
}

impl OpenAIProxy {
    /// Create a new OpenAI proxy client
    pub fn new(api_key: String) -> Self {
        Self {
            client: Client::new(),
            api_key,
            base_url: "https://api.openai.com/v1".to_string(),
        }
    }

    /// Create a new proxy with a custom base URL (for testing or alternative endpoints)
    #[allow(dead_code)]
    pub fn with_base_url(api_key: String, base_url: String) -> Self {
        Self {
            client: Client::new(),
            api_key,
            base_url,
        }
    }

    /// Forward a chat completion request to OpenAI
    pub async fn chat_completion(
        &self,
        mut request: ChatCompletionRequest,
    ) -> Result<ChatCompletionResponse> {
        // Ensure streaming is disabled for non-streaming requests
        request.stream = Some(false);

        let url = format!("{}/chat/completions", self.base_url);

        let response = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await
            .context("Failed to send request to OpenAI")?;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response
                .text()
                .await
                .unwrap_or_else(|_| "Unknown error".to_string());
            anyhow::bail!("OpenAI API error ({}): {}", status, error_text);
        }

        let completion = response
            .json::<ChatCompletionResponse>()
            .await
            .context("Failed to parse OpenAI response")?;

        Ok(completion)
    }

    /// Forward a streaming chat completion request to OpenAI
    /// Returns a stream of SSE-formatted strings (including "data: " prefix and [DONE])
    pub async fn chat_completion_stream(
        &self,
        mut request: ChatCompletionRequest,
    ) -> Result<Pin<Box<dyn Stream<Item = Result<String>> + Send>>> {
        // Ensure streaming is enabled
        request.stream = Some(true);

        let url = format!("{}/chat/completions", self.base_url);

        let response = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await
            .context("Failed to send streaming request to OpenAI")?;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response
                .text()
                .await
                .unwrap_or_else(|_| "Unknown error".to_string());
            anyhow::bail!("OpenAI API error ({}): {}", status, error_text);
        }

        // Stream the raw bytes and convert to SSE lines
        let stream = response.bytes_stream();
        let mut buffer = String::new();

        let sse_stream = stream.flat_map(move |result| {
            match result {
                Ok(bytes) => {
                    let text = match String::from_utf8(bytes.to_vec()) {
                        Ok(t) => t,
                        Err(e) => {
                            return stream::iter(vec![Err(anyhow::anyhow!(
                                "Invalid UTF-8 in stream: {}",
                                e
                            ))])
                        }
                    };

                    buffer.push_str(&text);

                    // SSE format: "data: {...}\n\n" or "data: [DONE]\n\n"
                    // Extract all complete SSE messages
                    let mut messages = Vec::new();
                    while let Some(pos) = buffer.find("\n\n") {
                        let message = buffer[..pos + 2].to_string(); // Include the \n\n
                        buffer.drain(..pos + 2);
                        if !message.trim().is_empty() {
                            messages.push(Ok(message));
                        }
                    }

                    stream::iter(messages)
                }
                Err(e) => stream::iter(vec![Err(anyhow::anyhow!(
                    "Failed to read stream chunk: {}",
                    e
                ))]),
            }
        });

        Ok(Box::pin(sse_stream))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_proxy_creation() {
        let proxy = OpenAIProxy::new("test-key".to_string());
        assert_eq!(proxy.base_url, "https://api.openai.com/v1");
    }

    #[test]
    fn test_proxy_with_custom_url() {
        let proxy =
            OpenAIProxy::with_base_url("test-key".to_string(), "http://localhost:8080".to_string());
        assert_eq!(proxy.base_url, "http://localhost:8080");
    }
}
