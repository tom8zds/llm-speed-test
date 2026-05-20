mod api;
mod speed_test;
mod tui;
mod types;

use crate::speed_test::SpeedTestRunner;
use crate::types::TestConfig;
use anyhow::Result;
use clap::Parser;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    #[arg(short, long, env = "LLM_API_BASE_URL")]
    base_url: String,
    
    #[arg(short, long, env = "LLM_API_KEY")]
    api_key: String,
    
    #[arg(short, long, default_value = "3")]
    rounds: usize,
    
    #[arg(short, long, default_value = "256")]
    max_tokens: usize,
    
    #[arg(short, long, default_value = "120")]
    timeout: u64,
    
    #[arg(short, long, default_value = "2")]
    delay: u64,
    
    #[arg(short, long)]
    prompt_file: Option<PathBuf>,
    
    #[arg(short, long)]
    no_tui: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    
    let test_prompt = if let Some(file) = &args.prompt_file {
        std::fs::read_to_string(file)?
    } else {
        "Please write a detailed explanation of how neural networks work, including their architecture, training process, and applications in modern AI systems. Be comprehensive and technical.".to_string()
    };
    
    let config = TestConfig {
        base_url: args.base_url.trim_end_matches('/').to_string(),
        api_key: args.api_key,
        test_rounds: args.rounds,
        test_prompt,
        max_tokens: args.max_tokens,
        timeout_secs: args.timeout,
        delay_secs: args.delay,
    };
    
    if args.no_tui {
        run_simple_mode(config).await
    } else {
        tui::run_tui(config).await
    }
}

async fn run_simple_mode(config: TestConfig) -> Result<()> {
    println!("Fetching model list...");
    let runner = SpeedTestRunner::new(config);
    let models = runner.fetch_models().await?;
    
    println!("Found {} models:\n", models.len());
    for model in &models {
        println!("  - {}", model);
    }
    
    println!("\nStarting speed tests...\n");
    let results = runner.run_all_tests(models).await?;
    
    println!("\n{:=<100}", "");
    println!("{:<30} {:>12} {:>15} {:>15} {:>12}", 
             "Model", "First Token", "Input T/s", "Output T/s", "Duration");
    println!("{:=<100}", "");
    
    for result in results {
        println!("{:<30} {:>10.0}ms {:>14.1} {:>14.1} {:>10.1}s",
                 result.model,
                 result.avg_first_token_latency,
                 result.avg_input_tokens_per_second,
                 result.avg_output_tokens_per_second,
                 result.avg_total_duration);
    }
    
    Ok(())
}