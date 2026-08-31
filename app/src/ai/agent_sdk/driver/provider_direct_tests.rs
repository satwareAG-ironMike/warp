use serde_json::json;

use super::*;

fn sample_messages() -> Vec<ChatMessage> {
    vec![ChatMessage {
        role: "user".into(),
        content: "list the files in the current directory".into(),
    }]
}

fn sample_tools() -> Vec<ToolDefinition> {
    vec![ToolDefinition {
        name: "run_command".into(),
        description: Some("Run a shell command".into()),
        parameters: json!({
            "type": "object",
            "properties": { "command": { "type": "string" } },
            "required": ["command"]
        }),
    }]
}

#[test]
fn resolve_api_key_with_returns_non_empty_value() {
    let key = resolve_api_key_with("TEST_KEY", |name| {
        (name == "TEST_KEY").then(|| "secret-value".to_string())
    });
    assert_eq!(key.unwrap(), "secret-value");
}

#[test]
fn resolve_api_key_with_rejects_missing_and_blank() {
    assert!(matches!(
        resolve_api_key_with("MISSING_KEY", |_| None),
        Err(ProviderDirectError::MissingApiKey(_))
    ));
    assert!(matches!(
        resolve_api_key_with("BLANK_KEY", |_| Some("   ".to_string())),
        Err(ProviderDirectError::MissingApiKey(_))
    ));
}

#[test]
fn resolve_api_key_reads_real_env() {
    // The real env path cannot exercise the success branch without unsafe env
    // mutation (Rust 2024); assert the error arm for a name no environment
    // realistically defines. The success branch is covered via
    // resolve_api_key_with above.
    assert!(matches!(
        resolve_api_key("PROVIDER_DIRECT_DEFINITELY_UNSET_VAR_XYZ"),
        Err(ProviderDirectError::MissingApiKey(_))
    ));
}

/// Asserts the wire request: path, auth header, exact body field set (no key
/// in the body), and that a tool-call response parses into the typed model.
#[tokio::test]
async fn chat_completions_sends_exact_request_and_parses_tool_calls() {
    let mut server = mockito::Server::new_async().await;

    let response_body = json!({
        "choices": [{
            "message": {
                "role": "assistant",
                "content": null,
                "tool_calls": [{
                    "id": "call_1",
                    "type": "function",
                    "function": {
                        "name": "run_command",
                        "arguments": "{\"command\":\"ls\"}"
                    }
                }]
            }
        }],
        "usage": { "prompt_tokens": 12, "completion_tokens": 5 }
    });

    let expected_body = json!({
        "model": "qwen3-35b-a3b",
        "messages": [{ "role": "user", "content": "list the files" }],
        "tools": [{
            "type": "function",
            "function": {
                "name": "run_command",
                "description": "Run a shell command",
                "parameters": {
                    "type": "object",
                    "properties": { "command": { "type": "string" } },
                    "required": ["command"]
                }
            }
        }],
        "stream": false
    });

    let mock = server
        .mock("POST", "/v1/chat/completions")
        .match_header("authorization", "Bearer secret-key")
        // Exact JSON equality proves nothing beyond the declared fields is
        // sent (in particular: no API key material in the body).
        .match_body(mockito::Matcher::Json(expected_body))
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(response_body.to_string())
        .create_async()
        .await;

    let response = chat_completions(
        &format!("{}/v1", server.url()),
        "secret-key",
        "qwen3-35b-a3b",
        vec![ChatMessage {
            role: "user".into(),
            content: "list the files".into(),
        }],
        sample_tools(),
    )
    .await
    .unwrap();

    mock.assert_async().await;
    assert_eq!(response.choices.len(), 1);
    let message = &response.choices[0].message;
    assert_eq!(message.tool_calls.len(), 1);
    assert_eq!(message.tool_calls[0].function.name, "run_command");
    assert_eq!(message.tool_calls[0].id, "call_1");
    assert_eq!(response.usage.prompt_tokens, 12);
    assert_eq!(response.usage.completion_tokens, 5);
}

#[tokio::test]
async fn chat_completions_maps_error_status_with_body() {
    let mut server = mockito::Server::new_async().await;

    let mock = server
        .mock("POST", "/v1/chat/completions")
        .with_status(401)
        .with_body(r#"{"error": "bad key"}"#)
        .create_async()
        .await;

    let err = chat_completions(
        &format!("{}/v1", server.url()),
        "wrong-key",
        "qwen3-35b-a3b",
        sample_messages(),
        sample_tools(),
    )
    .await
    .unwrap_err();

    mock.assert_async().await;
    match err {
        ProviderDirectError::Response { status, body } => {
            assert_eq!(status, 401);
            assert!(body.contains("bad key"));
        }
        other => panic!("Expected Response error, got {other:?}"),
    }
}

#[tokio::test]
async fn chat_completions_trailing_slash_endpoint_does_not_double_slash() {
    let mut server = mockito::Server::new_async().await;

    let mock = server
        .mock("POST", "/v1/chat/completions")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(
            json!({ "choices": [{ "message": { "content": "ok", "tool_calls": [] } }] })
                .to_string(),
        )
        .create_async()
        .await;

    let response = chat_completions(
        &format!("{}/v1/", server.url()),
        "k",
        "m",
        sample_messages(),
        vec![],
    )
    .await
    .unwrap();

    mock.assert_async().await;
    assert_eq!(response.choices[0].message.content.as_deref(), Some("ok"));
    assert!(response.choices[0].message.tool_calls.is_empty());
}
