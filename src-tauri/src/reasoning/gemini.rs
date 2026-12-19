use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GeminiRequest {
    system_instruction: SystemInstruction,
    contents: Vec<Content>,
    generation_config: GenerationConfig,
}

#[derive(Serialize)]
struct SystemInstruction {
    parts: Vec<RequestPart>,
}

#[derive(Serialize)]
struct Content {
    role: Option<String>,
    parts: Vec<RequestPart>,
}

#[derive(Serialize)]
struct RequestPart {
    text: String,
}

#[derive(Deserialize)]
struct ResponseContent {
    parts: Vec<ResponsePart>,
}

#[derive(Deserialize)]
struct ResponsePart {
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    thought: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ThinkingConfig {
    thinking_level: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GenerationConfig {
    max_output_tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thinking_config: Option<ThinkingConfig>,
}

#[derive(Deserialize)]
struct GeminiResponse {
    candidates: Vec<Candidate>,
}

#[derive(Deserialize)]
struct Candidate {
    content: ResponseContent,
}

/// Google deprecated `temperature`, `top_p`, and `top_k` on Gemini 3.5+ and
/// Gemini 4 / Helium models (future models may reject them with HTTP 400).
fn gemini_omits_temperature(model: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "gemini-4",
        "gemini-helium",
        "gemini-3.8",
        "gemini-3.7",
        "gemini-3.6",
        "gemini-3.5",
    ];
    PREFIXES.iter().any(|p| model.starts_with(p))
}

/// Choose the lowest supported thinking level for reasoning-enabled Gemini
/// models so dictation cleanup stays fast and cheap.
fn gemini_thinking_level(model: &str) -> Option<&'static str> {
    if model.starts_with("gemini-helium") {
        Some("minimal")
    } else if model.starts_with("gemini-4") || model.starts_with("gemini-3.8") {
        Some("low")
    } else {
        None
    }
}

fn build_request(
    model: &str,
    system_prompt: &str,
    user_text: &str,
    max_tokens: Option<u32>,
    temperature: Option<f64>,
) -> GeminiRequest {
    let thinking_level = gemini_thinking_level(model);
    let max_output_tokens = max_tokens.unwrap_or(if thinking_level.is_some() { 8192 } else { 2048 });
    GeminiRequest {
        system_instruction: SystemInstruction {
            parts: vec![RequestPart {
                text: system_prompt.to_string(),
            }],
        },
        contents: vec![Content {
            role: Some("user".to_string()),
            parts: vec![RequestPart {
                text: user_text.to_string(),
            }],
        }],
        generation_config: GenerationConfig {
            max_output_tokens,
            temperature: if gemini_omits_temperature(model) {
                None
            } else {
                temperature
            },
            thinking_config: thinking_level.map(|thinking_level| ThinkingConfig { thinking_level }),
        },
    }
}

fn extract_response_text(result: &GeminiResponse) -> String {
    result
        .candidates
        .first()
        .map(|c| {
            c.content
                .parts
                .iter()
                .filter(|p| !p.thought)
                .filter_map(|p| p.text.as_deref())
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default()
}

pub async fn complete(
    api_key: &str,
    model: &str,
    system_prompt: &str,
    user_text: &str,
    max_tokens: Option<u32>,
    temperature: Option<f64>,
) -> Result<String> {
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
        model, api_key
    );

    let request = build_request(model, system_prompt, user_text, max_tokens, temperature);

    let response = crate::http::HTTP_CLIENT
        .post(&url)
        .header("content-type", "application/json")
        .json(&request)
        .send()
        .await?;

    let response = crate::http::check_response(response, "Gemini API error").await?;

    let result: GeminiResponse = response.json().await?;

    Ok(extract_response_text(&result))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gemini_helium_uses_minimal_thinking_and_omits_temperature() {
        let body = serde_json::to_value(build_request(
            "gemini-helium",
            "sys",
            "text",
            None,
            Some(0.2),
        ))
        .unwrap();
        assert_eq!(body["generationConfig"]["thinkingConfig"]["thinkingLevel"], "minimal");
        assert!(body["generationConfig"].get("temperature").is_none());
        assert_eq!(body["generationConfig"]["maxOutputTokens"], 8192);
    }

    #[test]
    fn gemini_4_and_3_8_use_low_thinking_and_omit_temperature() {
        for model in [
            "gemini-4-carbon",
            "gemini-4-neon",
            "gemini-4-hydrogen",
            "gemini-3.8-flash",
        ] {
            let body = serde_json::to_value(build_request(
                model,
                "sys",
                "text",
                None,
                Some(0.2),
            ))
            .unwrap();
            assert_eq!(
                body["generationConfig"]["thinkingConfig"]["thinkingLevel"],
                "low",
                "{model}"
            );
            assert!(body["generationConfig"].get("temperature").is_none(), "{model}");
            assert_eq!(body["generationConfig"]["maxOutputTokens"], 8192, "{model}");
        }
    }

    #[test]
    fn gemini_3_5_flash_lite_omits_temperature_and_thinking_config() {
        let body = serde_json::to_value(build_request(
            "gemini-3.5-flash-lite",
            "sys",
            "text",
            None,
            Some(0.2),
        ))
        .unwrap();
        assert!(body["generationConfig"].get("temperature").is_none());
        assert!(body["generationConfig"].get("thinkingConfig").is_none());
        assert_eq!(body["generationConfig"]["maxOutputTokens"], 2048);
    }

    #[test]
    fn response_parser_skips_thought_parts() {
        let resp: GeminiResponse = serde_json::from_str(
            r#"{
                "candidates": [{
                    "content": {
                        "parts": [
                            {"text": "internal reasoning", "thought": true},
                            {"text": "Hello, "},
                            {"text": "world."}
                        ]
                    }
                }]
            }"#,
        )
        .unwrap();
        assert_eq!(extract_response_text(&resp), "Hello, world.");
    }
}
