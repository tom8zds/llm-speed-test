use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct TestConfig {
    pub base_url: String,
    pub api_key: String,
    pub test_rounds: usize,
    pub test_prompt: String,
    pub max_tokens: usize,
    pub timeout_secs: u64,
    pub delay_secs: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<Message>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModelListResponse {
    pub data: Vec<ModelInfo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub object: Option<String>,
    pub created: Option<i64>,
    pub owned_by: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChatCompletionChunk {
    pub id: Option<String>,
    pub object: Option<String>,
    pub created: Option<i64>,
    pub model: Option<String>,
    pub choices: Vec<ChunkChoice>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChunkChoice {
    pub index: Option<i32>,
    pub delta: Delta,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Delta {
    pub role: Option<String>,
    pub content: Option<String>,
    #[serde(default)]
    pub reasoning_content: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SpeedTestResult {
    pub model: String,
    pub round: usize,
    pub first_token_latency_ms: f64,
    pub first_reasoning_token_latency_ms: f64,
    pub input_tokens_per_second: f64,
    pub output_tokens_per_second: f64,
    pub reasoning_tokens_per_second: f64,
    pub total_duration_secs: f64,
    pub input_tokens: usize,
    pub output_tokens: usize,
    pub reasoning_tokens: usize,
}

#[derive(Debug, Clone)]
pub struct AverageResult {
    pub model: String,
    pub avg_first_token_latency: f64,
    pub avg_first_reasoning_token_latency: f64,
    pub avg_input_tokens_per_second: f64,
    pub avg_output_tokens_per_second: f64,
    pub avg_reasoning_tokens_per_second: f64,
    pub avg_total_duration: f64,
    pub avg_output_tokens: f64,
    pub avg_reasoning_tokens: f64,
    pub rounds: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TestStatus {
    Pending,
    Running(usize),
    Completed,
    Failed(String),
}