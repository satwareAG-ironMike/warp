//! Client-direct inference against an OpenAI-compatible endpoint.
//!
//! Requests go straight from this process to the configured `provider_endpoint`
//! with no warp.dev relay: the endpoint URL is the only destination, the API
//! key is read from the environment at call time, and the key value is never
//! logged, persisted, or included in the request body. Spec Phase 2
//! (`specs/satware-gdpr-local-mode/tech.md`), issues #2 #3.
// jane: allow(dead_code) until the driver tool-loop slice consumes this
// module; the HTTP surface + tests land first so the integration reviews
// against a proven client.

#![allow(dead_code)]

use serde::{Deserialize, Serialize};

/// Error type for client-direct provider calls.
#[derive(Debug, thiserror::Error)]
pub enum ProviderDirectError {
    #[error("provider API key environment variable '{0}' is not set")]
    MissingApiKey(String),
    #[error("provider request failed: {0}")]
    Request(#[from] reqwest::Error),
    #[error("provider returned {status}: {body}")]
    Response { status: u16, body: String },
}

/// A chat message in the OpenAI-compatible request format.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

/// A callable tool advertised to the provider (OpenAI function format).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ToolDefinition {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// JSON schema for the function parameters.
    pub parameters: serde_json::Value,
}

/// A tool call requested by the model in a completion response.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct ToolCall {
    pub id: String,
    /// OpenAI sends the literal name of the called function here.
    #[serde(rename = "type")]
    pub call_type: String,
    pub function: ToolCallFunction,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct ToolCallFunction {
    pub name: String,
    /// JSON-encoded arguments string per the OpenAI wire format.
    pub arguments: String,
}

/// Token usage reported by the provider, in provider-reported units.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
pub struct TokenUsage {
    #[serde(default)]
    pub prompt_tokens: u64,
    #[serde(default)]
    pub completion_tokens: u64,
}

/// The message body of a completion response.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct ResponseMessage {
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub tool_calls: Vec<ToolCall>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChatCompletionResponse {
    pub choices: Vec<ChatCompletionChoice>,
    #[serde(default)]
    pub usage: TokenUsage,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChatCompletionChoice {
    pub message: ResponseMessage,
}

/// Request body for `POST {endpoint}/chat/completions`. Serialized fields are
/// exhaustive: nothing beyond these fields is ever sent.
#[derive(Debug, Serialize)]
struct ChatCompletionRequest<'a> {
    model: &'a str,
    messages: &'a [ChatMessage],
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<WireToolDefinition<'a>>>,
    /// Non-streaming for the first slice; SSE streaming follows.
    stream: bool,
}

/// OpenAI wire format for a function tool: `{"type": "function", "function":
/// {...}}` wrapping the flat [`ToolDefinition`].
#[derive(Debug, Serialize)]
struct WireToolDefinition<'a> {
    #[serde(rename = "type")]
    tool_type: &'a str,
    function: &'a ToolDefinition,
}

/// Reads the provider API key from the environment at call time.
pub fn resolve_api_key(env_ref: &str) -> Result<String, ProviderDirectError> {
    let key =
        std::env::var(env_ref).map_err(|_| ProviderDirectError::MissingApiKey(env_ref.into()))?;
    if key.trim().is_empty() {
        return Err(ProviderDirectError::MissingApiKey(env_ref.into()));
    }
    Ok(key)
}

/// Resolves the API key through an injected lookup (test seam over
/// [`resolve_api_key`]).
fn resolve_api_key_with(
    env_ref: &str,
    lookup: impl Fn(&str) -> Option<String>,
) -> Result<String, ProviderDirectError> {
    lookup(env_ref)
        .filter(|key| !key.trim().is_empty())
        .ok_or_else(|| ProviderDirectError::MissingApiKey(env_ref.into()))
}

/// POSTs a non-streaming chat completion to `{endpoint}/chat/completions`.
pub async fn chat_completions(
    endpoint: &str,
    api_key: &str,
    model: &str,
    messages: Vec<ChatMessage>,
    tools: Vec<ToolDefinition>,
) -> Result<ChatCompletionResponse, ProviderDirectError> {
    let url = format!("{}/chat/completions", endpoint.trim_end_matches('/'));
    let wire_tools: Option<Vec<WireToolDefinition>> = (!tools.is_empty()).then(|| {
        tools
            .iter()
            .map(|tool| WireToolDefinition {
                tool_type: "function",
                function: tool,
            })
            .collect()
    });
    let body = ChatCompletionRequest {
        model,
        messages: &messages,
        tools: wire_tools,
        stream: false,
    };

    let client = reqwest::Client::new();
    let response = client
        .post(url)
        .bearer_auth(api_key)
        .json(&body)
        .send()
        .await?;

    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(ProviderDirectError::Response {
            status: status.as_u16(),
            body,
        });
    }

    Ok(response.json().await?)
}

#[cfg(test)]
#[path = "provider_direct_tests.rs"]
mod tests;
