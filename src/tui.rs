use crate::speed_test::SpeedTestRunner;
use crate::types::*;
use anyhow::Result;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, Cell, Paragraph, Row, Table, Wrap},
    Frame, Terminal,
};
use std::io;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
pub struct ModelTestState {
    pub model: String,
    pub current_round: usize,
    pub total_rounds: usize,
    pub results: Vec<SpeedTestResult>,
    pub status: ModelStatus,
    pub error: Option<String>,
    pub first_reasoning_token_latency_ms: f64,
    pub reasoning_tokens_per_second: f64,
    pub reasoning_tokens: usize,
    pub first_output_token_latency_ms: f64,
    pub output_tokens_per_second: f64,
    pub output_tokens: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModelStatus {
    Pending,
    Testing,
    Completed,
    Failed,
}

pub struct AppState {
    pub models: Vec<ModelTestState>,
    pub current_model_index: usize,
    pub status: String,
    pub is_running: bool,
    pub global_error: Option<String>,
    pub test_rounds: usize,
    pub scroll_offset: usize,
    pub loading_dots: usize,
    pub last_loading_update: Instant,
    pub prompt: String,
    pub current_output: String,
    pub current_reasoning: String,
    pub current_testing_model: Option<String>,
}

impl AppState {
    pub fn new(prompt: String) -> Self {
        Self {
            models: Vec::new(),
            current_model_index: 0,
            status: "Initializing...".to_string(),
            is_running: false,
            global_error: None,
            test_rounds: 3,
            scroll_offset: 0,
            loading_dots: 0,
            last_loading_update: Instant::now(),
            prompt,
            current_output: String::new(),
            current_reasoning: String::new(),
            current_testing_model: None,
        }
    }
    
    pub fn update_loading_dots(&mut self) {
        if self.last_loading_update.elapsed() > Duration::from_millis(200) {
            self.loading_dots = (self.loading_dots + 1) % 4;
            self.last_loading_update = Instant::now();
        }
    }
    
    pub fn get_loading_text(&self) -> String {
        let dots = ".".repeat(self.loading_dots);
        format!("loading{}", dots)
    }
    
    pub fn get_model_average(&self, model_idx: usize) -> Option<AverageResult> {
        if model_idx >= self.models.len() {
            return None;
        }
        
        let model_state = &self.models[model_idx];
        if model_state.results.is_empty() {
            return None;
        }
        
        let count = model_state.results.len();
        let sum: SpeedTestResult = model_state.results.iter().fold(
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
        
        Some(AverageResult {
            model: model_state.model.clone(),
            avg_first_token_latency: sum.first_token_latency_ms / count as f64,
            avg_first_reasoning_token_latency: sum.first_reasoning_token_latency_ms / count as f64,
            avg_input_tokens_per_second: sum.input_tokens_per_second / count as f64,
            avg_output_tokens_per_second: sum.output_tokens_per_second / count as f64,
            avg_reasoning_tokens_per_second: sum.reasoning_tokens_per_second / count as f64,
            avg_total_duration: sum.total_duration_secs / count as f64,
            avg_output_tokens: sum.output_tokens as f64 / count as f64,
            avg_reasoning_tokens: sum.reasoning_tokens as f64 / count as f64,
            rounds: count,
        })
    }
    
    pub fn completed_count(&self) -> usize {
        self.models.iter().filter(|m| m.status == ModelStatus::Completed).count()
    }
    
    pub fn failed_count(&self) -> usize {
        self.models.iter().filter(|m| m.status == ModelStatus::Failed).count()
    }
    
    pub fn total_count(&self) -> usize {
        self.models.len()
    }
}

pub async fn run_tui(config: TestConfig) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    
    let prompt = config.test_prompt.clone();
    let (tx, mut rx) = mpsc::channel::<AppEvent>(100);
    let state = Arc::new(Mutex::new(AppState::new(prompt)));
    
    let state_clone = state.clone();
    let tx_clone = tx.clone();
    tokio::spawn(async move {
        run_tests(state_clone, tx_clone, config).await;
    });
    
    let res = run_app(&mut terminal, state.clone(), &mut rx).await;
    
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;
    
    res
}

pub enum AppEvent {
    ModelsFetched(Vec<String>, usize),
    TestStarting { model: String, round: usize, total_rounds: usize },
    TestProgress { model: String, round: usize, tokens: usize },
    TestRoundComplete { model: String, round: usize, result: SpeedTestResult },
    ModelComplete { model: String },
    ModelFailed { model: String, error: String },
    AllTestsComplete,
    GlobalError(String),
    Log(String),
}

async fn run_tests(
    state: Arc<Mutex<AppState>>,
    tx: mpsc::Sender<AppEvent>,
    config: TestConfig,
) {
    tx.send(AppEvent::Log("Fetching model list from API...".to_string())).await.ok();
    let runner = SpeedTestRunner::new(config);
    
    {
        let mut s = state.lock().unwrap();
        s.status = "Fetching models...".to_string();
    }
    
    match runner.fetch_models().await {
        Ok(models) => {
            tx.send(AppEvent::Log(format!("Found {} models", models.len()))).await.ok();
            
            if models.is_empty() {
                tx.send(AppEvent::GlobalError("No models found".to_string())).await.ok();
                return;
            }
            
            let model_states: Vec<ModelTestState> = models.iter().map(|m| {
                ModelTestState {
                    model: m.clone(),
                    current_round: 0,
                    total_rounds: runner.config.test_rounds,
                    results: Vec::new(),
                    status: ModelStatus::Pending,
                    error: None,
                    first_reasoning_token_latency_ms: 0.0,
                    reasoning_tokens_per_second: 0.0,
                    reasoning_tokens: 0,
                    first_output_token_latency_ms: 0.0,
                    output_tokens_per_second: 0.0,
                    output_tokens: 0,
                }
            }).collect();
            
            {
                let mut s = state.lock().unwrap();
                s.models = model_states;
                s.test_rounds = runner.config.test_rounds;
                s.is_running = true;
                s.status = format!("Starting tests for {} models...", models.len());
            }
            
            tx.send(AppEvent::ModelsFetched(models.clone(), runner.config.test_rounds)).await.ok();
            
            for (idx, model) in models.iter().enumerate() {
                tx.send(AppEvent::Log(format!("[{}/{}] Starting test for: {}", idx + 1, models.len(), model))).await.ok();
                
                {
                    let mut s = state.lock().unwrap();
                    s.models[idx].status = ModelStatus::Testing;
                }
                
                let mut round_results = Vec::new();
                
                for round in 1..=runner.config.test_rounds {
                    tx.send(AppEvent::TestStarting {
                        model: model.clone(),
                        round,
                        total_rounds: runner.config.test_rounds,
                    }).await.ok();
                    
                    tx.send(AppEvent::Log(format!("  Round {} - Sending request...", round))).await.ok();
                    
let state_output = state.clone();
                    
                    {
                        let mut s = state.lock().unwrap();
                        s.current_testing_model = Some(model.clone());
                        s.current_output = String::new();
                        s.current_reasoning = String::new();
                    }
                    
                    let state_clone = state.clone();
                    match runner.run_single_test_with_output(model, round, |content, reasoning| {
                        let mut s = state_clone.lock().unwrap();
                        if !reasoning.is_empty() {
                            s.current_reasoning.push_str(reasoning);
                            if s.current_reasoning.chars().count() > 500 {
                                let chars = s.current_reasoning.chars().collect::<Vec<_>>();
                                s.current_reasoning = chars[chars.len()-500..].iter().collect();
                            }
                        }
                        if !content.is_empty() {
                            s.current_output.push_str(content);
                            if s.current_output.chars().count() > 1000 {
                                let chars = s.current_output.chars().collect::<Vec<_>>();
                                s.current_output = chars[chars.len()-1000..].iter().collect();
                            }
                        }
                    }).await {
                        Ok((result, _output)) => {
                            tx.send(AppEvent::Log(format!("  Round {} - First token: {:.0}ms, Output: {:.1} tok/s", 
                                round, result.first_token_latency_ms, result.output_tokens_per_second))).await.ok();
                            
                            round_results.push(result.clone());
                            tx.send(AppEvent::TestRoundComplete {
                                model: model.clone(),
                                round,
                                result: result.clone(),
                            }).await.ok();
                            
                            {
                                let mut s = state.lock().unwrap();
                                s.models[idx].results.push(result);
                            }
                            
                            if round < runner.config.test_rounds {
                                tx.send(AppEvent::Log(format!("  Waiting {}s before next round...", runner.config.delay_secs))).await.ok();
                                {
                                    let mut s = state.lock().unwrap();
                                    s.current_output = String::new();
                                }
                                tokio::time::sleep(tokio::time::Duration::from_secs(runner.config.delay_secs)).await;
                            }
                        }
                        Err(e) => {
                            tx.send(AppEvent::Log(format!("  Round {} - FAILED: {}", round, e))).await.ok();
                            tx.send(AppEvent::ModelFailed {
                                model: model.clone(),
                                error: e.to_string(),
                            }).await.ok();
                            
                            {
                                let mut s = state.lock().unwrap();
                                s.models[idx].error = Some(e.to_string());
                            }
                            
                            if round < runner.config.test_rounds {
                                tx.send(AppEvent::Log(format!("  Waiting {}s before retry...", runner.config.delay_secs))).await.ok();
                                tokio::time::sleep(tokio::time::Duration::from_secs(runner.config.delay_secs)).await;
                            }
                        }
                    }
                }
                
                if round_results.len() >= runner.config.test_rounds {
                    {
                        let mut s = state.lock().unwrap();
                        s.models[idx].status = ModelStatus::Completed;
                    }
                    tx.send(AppEvent::ModelComplete { model: model.clone() }).await.ok();
                    
                    if let Some(avg) = {
                        let s = state.lock().unwrap();
                        s.get_model_average(idx)
                    } {
                        tx.send(AppEvent::Log(format!("[{}/{}] {} completed - Avg first token: {:.0}ms, Avg output: {:.1} tok/s",
                            idx + 1, models.len(), model, avg.avg_first_token_latency, avg.avg_output_tokens_per_second))).await.ok();
                    }
                }
            }
            
            {
                let mut s = state.lock().unwrap();
                s.is_running = false;
                s.status = "All tests completed!".to_string();
            }
            
            tx.send(AppEvent::AllTestsComplete).await.ok();
            tx.send(AppEvent::Log("All tests completed successfully!".to_string())).await.ok();
        }
        Err(e) => {
            tx.send(AppEvent::Log(format!("Failed to fetch models: {}", e))).await.ok();
            tx.send(AppEvent::GlobalError(format!("Failed to fetch models: {}", e))).await.ok();
        }
    }
}

async fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    state: Arc<Mutex<AppState>>,
    rx: &mut mpsc::Receiver<AppEvent>,
) -> Result<()> {
    let mut logs: Vec<String> = Vec::new();
    let max_logs = 100;
    
    loop {
        {
            let mut s = state.lock().unwrap();
            s.update_loading_dots();
        }
        
        let state_clone = state.clone();
        let logs_clone = logs.clone();
        terminal.draw(|f| ui(f, state_clone, logs_clone)).map_err(|e| anyhow::anyhow!(e))?;
        
        if event::poll(Duration::from_millis(16))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Char('q') => return Ok(()),
                        KeyCode::Up | KeyCode::Char('k') => {
                            let mut s = state.lock().unwrap();
                            if s.scroll_offset > 0 {
                                s.scroll_offset -= 1;
                            }
                        }
                        KeyCode::Down | KeyCode::Char('j') => {
                            let mut s = state.lock().unwrap();
                            let max_scroll = s.models.len().saturating_sub(10);
                            if s.scroll_offset < max_scroll {
                                s.scroll_offset += 1;
                            }
                        }
                        KeyCode::Left | KeyCode::Char('h') => {
                            let mut s = state.lock().unwrap();
                            if s.current_model_index > 0 {
                                s.current_model_index -= 1;
                            }
                        }
                        KeyCode::Right | KeyCode::Char('l') => {
                            let mut s = state.lock().unwrap();
                            if s.current_model_index < s.models.len().saturating_sub(1) {
                                s.current_model_index += 1;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        
        while let Ok(event) = rx.try_recv() {
            let mut s = state.lock().unwrap();
            match event {
                AppEvent::ModelsFetched(_, rounds) => {
                    s.status = format!("Found {} models, {} rounds each", s.models.len(), rounds);
                }
                AppEvent::TestStarting { model, round, total_rounds } => {
                    s.status = format!("Testing {} (Round {}/{})", model, round, total_rounds);
                }
                AppEvent::TestProgress { model, round, tokens } => {
                    s.status = format!("Testing {} (Round {}) - {} tokens", model, round, tokens);
                }
                AppEvent::TestRoundComplete { model, round, result: _ } => {
                    s.status = format!("Completed round {} for {}", round, model);
                }
                AppEvent::ModelComplete { model } => {
                    s.status = format!("Model {} completed", model);
                }
                AppEvent::ModelFailed { model, error } => {
                    s.status = format!("Model {} failed: {}", model, error);
                }
                AppEvent::AllTestsComplete => {
                    s.status = "All tests completed!".to_string();
                }
                AppEvent::GlobalError(e) => {
                    s.global_error = Some(e);
                    s.is_running = false;
                }
                AppEvent::Log(msg) => {
                    logs.push(msg);
                    if logs.len() > max_logs {
                        logs.remove(0);
                    }
                }
            }
        }
    }
}

fn ui(f: &mut Frame, state: Arc<Mutex<AppState>>, _logs: Vec<String>) {
    let s = state.lock().unwrap();
    
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Min(15),
            Constraint::Length(3),
        ])
        .split(f.size());
    
    let title_text = if s.is_running {
        format!("LLM Speed Test - Running... ({}/{})", s.completed_count(), s.total_count())
    } else {
        format!("LLM Speed Test - Completed: {}, Failed: {}", s.completed_count(), s.failed_count())
    };
    
    let title = Paragraph::new(title_text)
        .style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
        .block(Block::default().borders(Borders::ALL));
    f.render_widget(title, chunks[0]);
    
    let status_style = if s.global_error.is_some() {
        Style::default().fg(Color::Red)
    } else if s.is_running {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::Green)
    };
    
    let status = Paragraph::new(s.status.as_str())
        .style(status_style)
        .block(Block::default().borders(Borders::ALL).title("Status"));
    f.render_widget(status, chunks[1]);
    
    if let Some(error) = &s.global_error {
        let error_para = Paragraph::new(error.as_str())
            .style(Style::default().fg(Color::Red))
            .block(Block::default().borders(Borders::ALL).title("Error"));
        f.render_widget(error_para, chunks[2]);
    } else {
        let middle_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(60),
                Constraint::Percentage(40),
            ])
            .split(chunks[2]);
        
        let header = Row::new(vec![
            Cell::from("Model").style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Cell::from("Think Lat").style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Cell::from("Think T/s").style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Cell::from("Think Tok").style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Cell::from("Out Lat").style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Cell::from("Out T/s").style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Cell::from("Out Tok").style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Cell::from("Duration").style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Cell::from("Status").style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
        ]);
        
        let visible_models = s.models.iter().skip(s.scroll_offset).take(15);
        let rows: Vec<Row> = visible_models.enumerate().map(|(idx, model_state)| {
            let actual_idx = s.scroll_offset + idx;
            let is_selected = actual_idx == s.current_model_index;
            
            let cells = if model_state.status == ModelStatus::Testing {
                let loading = s.get_loading_text();
                vec![
                    Cell::from(loading.clone()).style(Style::default().fg(Color::Yellow)),
                    Cell::from(loading.clone()).style(Style::default().fg(Color::Yellow)),
                    Cell::from(loading.clone()).style(Style::default().fg(Color::Yellow)),
                    Cell::from(loading.clone()).style(Style::default().fg(Color::Yellow)),
                    Cell::from(loading.clone()).style(Style::default().fg(Color::Yellow)),
                    Cell::from(loading.clone()).style(Style::default().fg(Color::Yellow)),
                    Cell::from(loading).style(Style::default().fg(Color::Yellow)),
                    Cell::from(format!("{} {}", model_state.current_round, model_state.total_rounds)),
                    Cell::from("Testing...").style(Style::default().fg(Color::Yellow)),
                ]
            } else if model_state.status == ModelStatus::Failed {
                vec![
                    Cell::from("-").style(Style::default().fg(Color::Red)),
                    Cell::from("-").style(Style::default().fg(Color::Red)),
                    Cell::from("-").style(Style::default().fg(Color::Red)),
                    Cell::from("-").style(Style::default().fg(Color::Red)),
                    Cell::from("-").style(Style::default().fg(Color::Red)),
                    Cell::from("-").style(Style::default().fg(Color::Red)),
                    Cell::from("-").style(Style::default().fg(Color::Red)),
                    Cell::from("-"),
                    Cell::from("FAILED").style(Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
                ]
            } else if model_state.status == ModelStatus::Pending {
                vec![
                    Cell::from("-").style(Style::default().fg(Color::Gray)),
                    Cell::from("-").style(Style::default().fg(Color::Gray)),
                    Cell::from("-").style(Style::default().fg(Color::Gray)),
                    Cell::from("-").style(Style::default().fg(Color::Gray)),
                    Cell::from("-").style(Style::default().fg(Color::Gray)),
                    Cell::from("-").style(Style::default().fg(Color::Gray)),
                    Cell::from("-").style(Style::default().fg(Color::Gray)),
                    Cell::from("-"),
                    Cell::from("Pending").style(Style::default().fg(Color::Gray)),
                ]
            } else {
                if let Some(avg) = s.get_model_average(actual_idx) {
                    vec![
                        if avg.avg_first_reasoning_token_latency > 0.0 {
                            Cell::from(format!("{:.0}ms", avg.avg_first_reasoning_token_latency)).style(Style::default().fg(Color::Magenta))
                        } else {
                            Cell::from("-").style(Style::default().fg(Color::Gray))
                        },
                        if avg.avg_reasoning_tokens_per_second > 0.0 {
                            Cell::from(format!("{:.1}", avg.avg_reasoning_tokens_per_second)).style(Style::default().fg(Color::Magenta))
                        } else {
                            Cell::from("-").style(Style::default().fg(Color::Gray))
                        },
                        if avg.avg_reasoning_tokens > 0.0 {
                            Cell::from(format!("{:.0}", avg.avg_reasoning_tokens)).style(Style::default().fg(Color::Magenta))
                        } else {
                            Cell::from("-").style(Style::default().fg(Color::Gray))
                        },
                        Cell::from(format!("{:.0}ms", avg.avg_first_token_latency)),
                        Cell::from(format!("{:.1}", avg.avg_output_tokens_per_second)).style(Style::default().fg(Color::Green)),
                        Cell::from(format!("{:.0}", avg.avg_output_tokens)).style(Style::default().fg(Color::Green)),
                        Cell::from(format!("{:.1}s", avg.avg_total_duration)),
                        Cell::from("Done").style(Style::default().fg(Color::Green)),
                    ]
                } else {
                    vec![
                        Cell::from("-"),
                        Cell::from("-"),
                        Cell::from("-"),
                        Cell::from("-"),
                        Cell::from("-"),
                        Cell::from("-"),
                        Cell::from("-"),
                        Cell::from("-"),
                        Cell::from("-"),
                    ]
                }
            };
            
            let model_name = if model_state.model.chars().count() > 20 {
                let chars = model_state.model.chars().collect::<Vec<_>>();
                format!("{}...", chars[..17].iter().collect::<String>())
            } else {
                model_state.model.clone()
            };
            
            let row_style = if is_selected {
                Style::default().bg(Color::DarkGray)
            } else {
                Style::default()
            };
            
            let mut all_cells = vec![Cell::from(model_name)];
            all_cells.extend(cells);
            
            Row::new(all_cells).style(row_style)
        }).collect();
        
        let widths = [
            Constraint::Length(23),
            Constraint::Length(9),
            Constraint::Length(9),
            Constraint::Length(9),
            Constraint::Length(8),
            Constraint::Length(8),
            Constraint::Length(8),
            Constraint::Length(8),
            Constraint::Length(10),
        ];
        
        let table = Table::new(rows, widths)
            .header(header)
            .block(Block::default().borders(Borders::ALL).title("Speed Test Results"))
            .column_spacing(1);
        
        f.render_widget(table, middle_chunks[0]);
        
        let right_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Percentage(25),
                Constraint::Percentage(35),
                Constraint::Percentage(40),
            ])
            .split(middle_chunks[1]);
        
        let prompt_display = if s.prompt.chars().count() > 300 {
            let chars = s.prompt.chars().collect::<Vec<_>>();
            format!("{}...\n\n[{} chars]", chars[..300].iter().collect::<String>(), s.prompt.chars().count())
        } else {
            s.prompt.clone()
        };
        
        let prompt_para = Paragraph::new(prompt_display)
            .style(Style::default().fg(Color::Cyan))
            .wrap(Wrap { trim: false })
            .block(Block::default().borders(Borders::ALL).title("Input Prompt"));
        f.render_widget(prompt_para, right_chunks[0]);
        
        let reasoning_display = if s.current_reasoning.is_empty() {
            if s.is_running {
                "Waiting for thinking..."
            } else {
                "No reasoning content"
            }
        } else {
            &s.current_reasoning
        };
        
        let reasoning_para = Paragraph::new(reasoning_display)
            .style(Style::default().fg(Color::Magenta))
            .wrap(Wrap { trim: false })
            .block(Block::default().borders(Borders::ALL).title("Thinking/Reasoning"));
        f.render_widget(reasoning_para, right_chunks[1]);
        
        let output_display = if s.current_output.is_empty() {
            if s.is_running {
                "Waiting for output..."
            } else {
                "No active test"
            }
        } else {
            &s.current_output
        };
        
        let output_para = Paragraph::new(output_display)
            .style(Style::default().fg(Color::White))
            .wrap(Wrap { trim: false })
            .block(Block::default().borders(Borders::ALL).title(
                if let Some(model) = &s.current_testing_model {
                    format!("Output: {}", model)
                } else {
                    "Output".to_string()
                }
            ));
        f.render_widget(output_para, right_chunks[2]);
    }
    
    let help = Paragraph::new("↑/k: Scroll Up | ↓/j: Scroll Down | ←/h/→/l: Select | q: Quit")
        .style(Style::default().fg(Color::Gray))
        .block(Block::default().borders(Borders::ALL));
    f.render_widget(help, chunks[3]);
}