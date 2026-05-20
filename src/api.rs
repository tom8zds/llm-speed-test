use crate::types::*;
use anyhow::{anyhow, Result};
use futures::StreamExt;
use reqwest::Client;
use std::time::{Duration, Instant};

pub struct ApiClient {
    client: Client,
    base_url: String,
    api_key: String,
    max_retries: usize,
}

impl ApiClient {
    pub fn new(config: &TestConfig) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .build()
            .expect("Failed to create HTTP client");
        
        Self {
            client,
            base_url: config.base_url.clone(),
            api_key: config.api_key.clone(),
            max_retries: 3,
        }
    }
    
    pub async fn fetch_models(&self) -> Result<Vec<String>> {
        let url = format!("{}/v1/models", self.base_url);
        
        for attempt in 0..self.max_retries {
            let response = self.client
                .get(&url)
                .header("Authorization", format!("Bearer {}", self.api_key))
                .send()
                .await?;
            
            if response.status().is_success() {
                let model_list: ModelListResponse = response.json().await?;
                let models: Vec<String> = model_list.data.into_iter()
                    .map(|m| m.id)
                    .collect();
                return Ok(models);
            }
            
            let status = response.status();
            
            if status.as_u16() == 429 {
                let retry_after = response.headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(5);
                
                if attempt < self.max_retries - 1 {
                    tokio::time::sleep(Duration::from_secs(retry_after)).await;
                    continue;
                }
            }
            
            let body = response.text().await.unwrap_or_default();
            return Err(anyhow!("Failed to fetch models: {} - {}", status, body));
        }
        
        Err(anyhow!("Failed to fetch models after {} retries", self.max_retries))
    }
    
    pub async fn run_speed_test<F>(&self, model: &str, prompt: &str, max_tokens: usize, mut on_output: F) -> Result<(SpeedTestResult, String)>
    where F: FnMut(&str, &str) + Send {
        let url = format!("{}/v1/chat/completions", self.base_url);
        
        let input_tokens = estimate_tokens(prompt);
        
        let request = ChatRequest {
            model: model.to_string(),
            messages: vec![Message {
                role: "user".to_string(),
                content: prompt.to_string(),
            }],
            max_tokens: Some(max_tokens),
            stream: Some(true),
        };
        
        let start_time = Instant::now();
        
        for attempt in 0..self.max_retries {
            let response = self.client
                .post(&url)
                .header("Authorization", format!("Bearer {}", self.api_key))
                .header("Content-Type", "application/json")
                .json(&request)
                .send()
                .await?;
            
            if !response.status().is_success() {
                let status = response.status();
                
                if status.as_u16() == 429 {
                    let retry_after = response.headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.parse::<u64>().ok())
                        .unwrap_or(10);
                    
                    if attempt < self.max_retries - 1 {
                        tokio::time::sleep(Duration::from_secs(retry_after)).await;
                        continue;
                    }
                    
                    let body = response.text().await.unwrap_or_default();
                    return Err(anyhow!("Rate limit exceeded for model {} after {} retries: {} - {}", 
                        model, self.max_retries, status, body));
                }
                
                let body = response.text().await.unwrap_or_default();
                return Err(anyhow!("API error for model {}: {} - {}", model, status, body));
            }
            
            let mut stream = response.bytes_stream();
            let mut first_reasoning_token_time: Option<Instant> = None;
            let mut reasoning_end_time: Option<Instant> = None;
            let mut first_output_after_reasoning_time: Option<Instant> = None;
            let mut reasoning_tokens = 0;
            let mut output_tokens = 0;
            let mut full_output = String::new();
            
            while let Some(chunk_result) = stream.next().await {
                let chunk = chunk_result?;
                let chunk_str = String::from_utf8_lossy(&chunk);
                
                for line in chunk_str.lines() {
                    if line.starts_with("data: ") {
                        let data = &line[6..];
                        if data == "[DONE]" {
                            continue;
                        }
                        
                        if let Ok(chunk_data) = serde_json::from_str::<ChatCompletionChunk>(data) {
                            if let Some(choice) = chunk_data.choices.first() {
                                let reasoning = choice.delta.reasoning_content.as_deref().unwrap_or("");
                                let content = choice.delta.content.as_deref().unwrap_or("");
                                
                                if !reasoning.is_empty() {
                                    if first_reasoning_token_time.is_none() {
                                        first_reasoning_token_time = Some(Instant::now());
                                    }
                                    reasoning_tokens += estimate_tokens(reasoning);
                                    on_output("", reasoning);
                                }
                                
                                if !content.is_empty() {
                                    if reasoning_tokens > 0 && reasoning_end_time.is_none() {
                                        reasoning_end_time = Some(Instant::now());
                                    }
                                    if reasoning_end_time.is_some() && first_output_after_reasoning_time.is_none() {
                                        first_output_after_reasoning_time = Some(Instant::now());
                                    } else if reasoning_tokens == 0 && first_output_after_reasoning_time.is_none() {
                                        first_output_after_reasoning_time = Some(Instant::now());
                                    }
                                    output_tokens += estimate_tokens(content);
                                    full_output.push_str(content);
                                    on_output(content, "");
                                }
                            }
                        }
                    }
                }
            }
            
            let total_duration = start_time.elapsed();
            let first_reasoning_token_latency = first_reasoning_token_time
                .map(|ft| (ft - start_time).as_secs_f64() * 1000.0)
                .unwrap_or(0.0);
            let reasoning_duration = reasoning_end_time
                .map(|ret| (ret - first_reasoning_token_time.unwrap_or(start_time)).as_secs_f64())
                .unwrap_or(0.0);
            let first_output_token_latency = first_output_after_reasoning_time
                .map(|fot| {
                    if reasoning_end_time.is_some() {
                        (fot - reasoning_end_time.unwrap()).as_secs_f64() * 1000.0
                    } else {
                        (fot - start_time).as_secs_f64() * 1000.0
                    }
                })
                .unwrap_or(0.0);
            let output_duration = if reasoning_end_time.is_some() {
                (total_duration.as_secs_f64() - reasoning_duration).max(0.0)
            } else {
                total_duration.as_secs_f64()
            };
            
            let input_tokens_per_second = if total_duration.as_secs_f64() > 0.0 {
                input_tokens as f64 / total_duration.as_secs_f64()
            } else {
                0.0
            };
            let reasoning_tokens_per_second = if reasoning_duration > 0.0 && reasoning_tokens > 0 {
                reasoning_tokens as f64 / reasoning_duration
            } else if total_duration.as_secs_f64() > 0.0 && reasoning_tokens > 0 {
                reasoning_tokens as f64 / total_duration.as_secs_f64()
            } else {
                0.0
            };
            let output_tokens_per_second = if output_duration > 0.0 && output_tokens > 0 {
                output_tokens as f64 / output_duration
            } else if total_duration.as_secs_f64() > 0.0 && output_tokens > 0 {
                output_tokens as f64 / total_duration.as_secs_f64()
            } else {
                0.0
            };
            
            return Ok((
                SpeedTestResult {
                    model: model.to_string(),
                    round: 0,
                    first_token_latency_ms: first_reasoning_token_latency.max(first_output_token_latency),
                    first_reasoning_token_latency_ms: first_reasoning_token_latency,
                    input_tokens_per_second,
                    output_tokens_per_second,
                    reasoning_tokens_per_second,
                    total_duration_secs: total_duration.as_secs_f64(),
                    input_tokens,
                    output_tokens,
                    reasoning_tokens,
                },
                full_output,
            ));
        }
        
        Err(anyhow!("Failed to test model {} after {} retries", model, self.max_retries))
    }
}

fn estimate_tokens(text: &str) -> usize {
    let char_count = text.chars().count();
    let byte_count = text.len();
    
    if byte_count == char_count {
        (char_count as f64 / 4.0).ceil() as usize
    } else {
        (char_count as f64 / 1.5).ceil() as usize
    }
}