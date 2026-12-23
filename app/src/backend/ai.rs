use std::time::Duration;

use anthropic::types::beta::messages::{
    BetaBase64ImageSourceMediaType, BetaContentBlock, BetaContentBlockParam, BetaEffortLevel,
    BetaFallbacksParam, BetaImageBlockParam, BetaJsonOutputFormat, BetaMessageParam,
    BetaOutputConfig, MessageCreateParams,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};

use super::config::AiConfig;
use crate::error::AppError;

const CLOUD_TIMEOUT: Duration = Duration::from_secs(180);
const OLLAMA_TIMEOUT: Duration = Duration::from_secs(20 * 60);
const MAX_OUTPUT_TOKENS: i64 = 16_000;

/// Ollama reads 4096 tokens by default on small machines and silently drops the rest.
const OLLAMA_CONTEXT_TOKENS: u32 = 8192;
const OLLAMA_OUTPUT_TOKENS: u32 = 4096;
const OLLAMA_MAX_CHARS: usize = 12_000;

pub enum Content {
    Text(String),
    Jpeg(Vec<u8>),
}

pub enum Ai {
    Claude {
        client: anthropic::Client,
        model: String,
    },
    OpenAi {
        client: reqwest::Client,
        url: String,
        key: String,
        model: String,
    },
    Ollama {
        client: reqwest::Client,
        url: String,
        model: String,
        text_model: String,
    },
}

impl Ai {
    pub fn new(config: &AiConfig) -> anyhow::Result<Self> {
        let client = |timeout| reqwest::Client::builder().timeout(timeout).build();
        Ok(match config.clone() {
            AiConfig::Claude { key, model } => Self::Claude {
                client: anthropic::Client::builder()
                    .api_key(key)
                    .timeout(CLOUD_TIMEOUT)
                    .build()?,
                model,
            },
            AiConfig::OpenAi { url, key, model } => Self::OpenAi {
                client: client(CLOUD_TIMEOUT)?,
                url,
                key,
                model,
            },
            AiConfig::Ollama {
                url,
                model,
                text_model,
            } => Self::Ollama {
                client: client(OLLAMA_TIMEOUT)?,
                url,
                model,
                text_model,
            },
        })
    }

    /// Answers with JSON that follows the schema.
    pub async fn ask(
        &self,
        instructions: &str,
        content: Content,
        schema: Value,
    ) -> Result<String, AppError> {
        match self {
            Self::Claude { client, model } => {
                ask_claude(client, model, instructions, content, schema).await
            }
            Self::OpenAi {
                client,
                url,
                key,
                model,
            } => {
                let content = match content {
                    Content::Text(text) => json!(text),
                    Content::Jpeg(image) => {
                        let url = format!("data:image/jpeg;base64,{}", STANDARD.encode(image));
                        json!([{ "type": "image_url", "image_url": { "url": url } }])
                    }
                };
                let request = client
                    .post(format!("{url}/chat/completions"))
                    .bearer_auth(key)
                    .json(&json!({
                        "model": model,
                        "max_completion_tokens": MAX_OUTPUT_TOKENS,
                        "response_format": {
                            "type": "json_schema",
                            "json_schema": { "name": "recipe", "strict": true, "schema": schema },
                        },
                        "messages": [
                            { "role": "system", "content": instructions },
                            { "role": "user", "content": content },
                        ],
                    }));
                let reply = send(request).await?;
                read_text(&reply, "/choices/0/message/content")
            }
            Self::Ollama {
                client,
                url,
                model,
                text_model,
            } => {
                let (model, message) = match content {
                    Content::Text(text) => {
                        let text: String = text.chars().take(OLLAMA_MAX_CHARS).collect();
                        (text_model, json!({ "role": "user", "content": text }))
                    }
                    Content::Jpeg(image) => {
                        let images = [STANDARD.encode(image)];
                        (
                            model,
                            json!({ "role": "user", "content": "", "images": images }),
                        )
                    }
                };
                let request = client.post(format!("{url}/api/chat")).json(&json!({
                    "model": model,
                    "stream": false,
                    "think": false,
                    "format": schema,
                    "options": {
                        "temperature": 0.1,
                        "num_ctx": OLLAMA_CONTEXT_TOKENS,
                        "num_predict": OLLAMA_OUTPUT_TOKENS,
                    },
                    "messages": [{ "role": "system", "content": instructions }, message],
                }));
                let reply = send(request).await?;
                read_text(&reply, "/message/content")
            }
        }
    }
}

async fn ask_claude(
    client: &anthropic::Client,
    model: &str,
    instructions: &str,
    content: Content,
    schema: Value,
) -> Result<String, AppError> {
    let content: BetaContentBlockParam = match content {
        Content::Text(text) => BetaContentBlockParam::text(text),
        Content::Jpeg(image) => {
            BetaImageBlockParam::from_bytes(image, BetaBase64ImageSourceMediaType::Jpeg).into()
        }
    };
    let output = BetaOutputConfig::new()
        .effort(BetaEffortLevel::Low)
        .format(BetaJsonOutputFormat::new(schema));
    let params = MessageCreateParams::new(
        model,
        [BetaMessageParam::user([content])],
        MAX_OUTPUT_TOKENS,
    )
    .system(instructions)
    .output_config(output)
    .add_beta("server-side-fallback-2026-07-01")
    .fallbacks(BetaFallbacksParam::Default);

    let message = client
        .beta()
        .messages()
        .create(params)
        .await
        .map_err(unavailable)?;
    let text = message.content.iter().rev().find_map(|block| match block {
        BetaContentBlock::Text(block) => Some(block.text.clone()),
        _ => None,
    });
    text.ok_or_else(|| {
        tracing::warn!(reason = ?message.stop_reason, "Claude did not answer");
        AppError::ImportUnreadable
    })
}

async fn send(request: reqwest::RequestBuilder) -> Result<Value, AppError> {
    let response = request.send().await.map_err(unavailable)?;
    let status = response.status();
    if !status.is_success() {
        let reason = response.text().await.unwrap_or_default();
        let reason: String = reason.chars().take(500).collect();
        tracing::warn!(%status, reason, "the AI service refused the request");
        return Err(AppError::ImportUnavailable);
    }
    response.json().await.map_err(unavailable)
}

fn read_text(reply: &Value, path: &str) -> Result<String, AppError> {
    let text = reply.pointer(path).and_then(Value::as_str);
    text.map(str::to_owned).ok_or(AppError::ImportUnreadable)
}

fn unavailable(error: impl std::fmt::Display) -> AppError {
    tracing::warn!(%error, "the AI service is not available");
    AppError::ImportUnavailable
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use anthropic::transport::mock::MockHttpClient;
    use axum::{Json, Router, http::HeaderMap};

    use super::*;

    /// Answers every request with the same reply and keeps the last one it got.
    async fn fake_service(reply: Value) -> (String, Arc<Mutex<Value>>) {
        let received = Arc::new(Mutex::new(Value::Null));
        let last = received.clone();
        let router = Router::new().fallback(async move |headers: HeaderMap, body: Json<Value>| {
            let key = headers
                .get("authorization")
                .and_then(|key| key.to_str().ok());
            *last.lock().unwrap() = json!({ "key": key, "body": body.0 });
            Json(reply)
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, router).await });
        (url, received)
    }

    fn text() -> Content {
        Content::Text("á".repeat(20_000))
    }

    #[tokio::test]
    async fn asks_claude() {
        let mock = MockHttpClient::new();
        let reply = json!({
            "id": "msg_1", "type": "message", "role": "assistant", "model": "claude-opus-5-6",
            "content": [
                { "type": "thinking", "thinking": "", "signature": "x" },
                { "type": "text", "text": "{\"title\":\"Flan\"}" },
            ],
            "stop_reason": "end_turn", "stop_sequence": null,
            "usage": { "input_tokens": 1, "output_tokens": 1 },
        });
        mock.push_json(200, reply.to_string());
        let ai = Ai::Claude {
            client: mock.client(),
            model: "claude-opus-5-6".into(),
        };
        let content = Content::Jpeg(vec![1, 2, 3]);
        let answer = ai
            .ask("Extract", content, json!({ "type": "object" }))
            .await;
        assert_eq!(answer.unwrap(), "{\"title\":\"Flan\"}");

        let request: Value = mock.requests()[0].json();
        assert_eq!(request["model"], "claude-opus-5-6");
        assert_eq!(request["fallbacks"], "default");
        assert_eq!(request["output_config"]["effort"], "low");
        assert_eq!(request["output_config"]["format"]["type"], "json_schema");
        let image = &request["messages"][0]["content"][0]["source"];
        assert_eq!(image["media_type"], "image/jpeg");
        assert_eq!(image["data"], "AQID");
    }

    #[tokio::test]
    async fn asks_openai() {
        let reply = json!({ "choices": [{ "message": { "content": "{}" } }] });
        let (url, received) = fake_service(reply).await;
        let config = AiConfig::OpenAi {
            url,
            key: "secret".into(),
            model: "some-model".into(),
        };
        let ai = Ai::new(&config).unwrap();
        let schema = json!({ "type": "object" });
        assert_eq!(ai.ask("Extract", text(), schema).await.unwrap(), "{}");

        let request = received.lock().unwrap().clone();
        assert_eq!(request["key"], "Bearer secret");
        assert_eq!(request["body"]["model"], "some-model");
        let format = &request["body"]["response_format"]["json_schema"];
        assert_eq!(format["strict"], true);
        let sent = request["body"]["messages"][1]["content"].as_str().unwrap();
        assert_eq!(sent.chars().count(), 20_000);
    }

    #[tokio::test]
    async fn asks_ollama_with_the_right_model() {
        let (url, received) = fake_service(json!({ "message": { "content": "{}" } })).await;
        let config = AiConfig::Ollama {
            url,
            model: "sees".into(),
            text_model: "reads".into(),
        };
        let ai = Ai::new(&config).unwrap();
        for (content, model) in [(text(), "reads"), (Content::Jpeg(vec![1]), "sees")] {
            ai.ask("Extract", content, json!({})).await.unwrap();
            let request = received.lock().unwrap()["body"].clone();
            assert_eq!(request["model"], model);
            assert_eq!(request["options"]["num_ctx"], 8192);
            let sent = request["messages"][1]["content"].as_str().unwrap();
            assert!(sent.chars().count() <= OLLAMA_MAX_CHARS);
        }
    }

    #[tokio::test]
    async fn a_missing_service_is_reported() {
        let config = AiConfig::Ollama {
            url: "http://127.0.0.1:9".into(),
            model: "a".into(),
            text_model: "a".into(),
        };
        let answer = Ai::new(&config).unwrap().ask("", text(), json!({})).await;
        assert_eq!(answer, Err(AppError::ImportUnavailable));
    }
}
