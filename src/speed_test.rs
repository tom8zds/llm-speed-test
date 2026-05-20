use crate::api::ApiClient;
use crate::types::*;
use anyhow::Result;

pub struct SpeedTestRunner {
    pub config: TestConfig,
    api_client: ApiClient,
}

impl SpeedTestRunner {
    pub fn new(config: TestConfig) -> Self {
        let api_client = ApiClient::new(&config);
        Self { config, api_client }
    }
    
    pub async fn fetch_models(&self) -> Result<Vec<String>> {
        self.api_client.fetch_models().await
    }
    
    pub async fn run_single_test_with_output<F>(&self, model: &str, round: usize, mut on_output: F) -> Result<(SpeedTestResult, String)>
    where F: FnMut(&str, &str) + Send {
        let (result, output) = self.api_client
            .run_speed_test(model, &self.config.test_prompt, self.config.max_tokens, |content, reasoning| {
                on_output(content, reasoning);
            })
            .await?;
        
        let mut result = result;
        result.round = round;
        Ok((result, output))
    }
    
    pub async fn run_model_tests(&self, model: &str) -> Result<AverageResult> {
        let mut results = Vec::new();
        
        for round in 1..=self.config.test_rounds {
            match self.run_single_test_with_output(model, round, |_, _| {}).await {
                Ok((result, _)) => results.push(result),
                Err(e) => {
                    eprintln!("Round {} failed for {}: {}", round, model, e);
                    if results.is_empty() {
                        return Err(e);
                    }
                }
            }
        }
        
        Ok(self.calculate_average(model, results))
    }
    
    pub async fn run_all_tests(&self, models: Vec<String>) -> Result<Vec<AverageResult>> {
        let mut all_results = Vec::new();
        
        for model in models {
            println!("\nTesting model: {}", model);
            match self.run_model_tests(&model).await {
                Ok(result) => {
                    println!("  First token latency: {:.0}ms", result.avg_first_token_latency);
                    println!("  Input speed: {:.1} tokens/s", result.avg_input_tokens_per_second);
                    println!("  Output speed: {:.1} tokens/s", result.avg_output_tokens_per_second);
                    all_results.push(result);
                }
                Err(e) => {
                    eprintln!("Failed to test model {}: {}", model, e);
                }
            }
        }
        
        Ok(all_results)
    }
    
    fn calculate_average(&self, model: &str, results: Vec<SpeedTestResult>) -> AverageResult {
        if results.is_empty() {
            return AverageResult {
                model: model.to_string(),
                avg_first_token_latency: 0.0,
                avg_first_reasoning_token_latency: 0.0,
                avg_input_tokens_per_second: 0.0,
                avg_output_tokens_per_second: 0.0,
                avg_reasoning_tokens_per_second: 0.0,
                avg_total_duration: 0.0,
                avg_output_tokens: 0.0,
                avg_reasoning_tokens: 0.0,
                rounds: 0,
            };
        }
        
        let count = results.len();
        let sum: SpeedTestResult = results.iter().fold(
            SpeedTestResult {
                model: String::new(),
                round: 0,
                first_token_latency_ms: 0.0,
                first_reasoning_token_latency_ms: 0.0,
                input_tokens_per_second: 0.0,
                output_tokens_per_second: 0.0,
                reasoning_tokens_per_second: 0.0,
                total_duration_secs: 0.0,
                input_tokens: 0,
                output_tokens: 0,
                reasoning_tokens: 0,
            },
            |acc, r| SpeedTestResult {
                model: acc.model,
                round: acc.round,
                first_token_latency_ms: acc.first_token_latency_ms + r.first_token_latency_ms,
                first_reasoning_token_latency_ms: acc.first_reasoning_token_latency_ms + r.first_reasoning_token_latency_ms,
                input_tokens_per_second: acc.input_tokens_per_second + r.input_tokens_per_second,
                output_tokens_per_second: acc.output_tokens_per_second + r.output_tokens_per_second,
                reasoning_tokens_per_second: acc.reasoning_tokens_per_second + r.reasoning_tokens_per_second,
                total_duration_secs: acc.total_duration_secs + r.total_duration_secs,
                input_tokens: acc.input_tokens + r.input_tokens,
                output_tokens: acc.output_tokens + r.output_tokens,
                reasoning_tokens: acc.reasoning_tokens + r.reasoning_tokens,
            },
        );
        
        AverageResult {
            model: model.to_string(),
            avg_first_token_latency: sum.first_token_latency_ms / count as f64,
            avg_first_reasoning_token_latency: sum.first_reasoning_token_latency_ms / count as f64,
            avg_input_tokens_per_second: sum.input_tokens_per_second / count as f64,
            avg_output_tokens_per_second: sum.output_tokens_per_second / count as f64,
            avg_reasoning_tokens_per_second: sum.reasoning_tokens_per_second / count as f64,
            avg_total_duration: sum.total_duration_secs / count as f64,
            avg_output_tokens: sum.output_tokens as f64 / count as f64,
            avg_reasoning_tokens: sum.reasoning_tokens as f64 / count as f64,
            rounds: count,
        }
    }
}