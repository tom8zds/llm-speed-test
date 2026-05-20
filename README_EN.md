# LLM Speed Test

English | [中文](README.md)

A Rust-based TUI (Terminal User Interface) tool for testing the speed of OpenAI-compatible API models.

## Features

- 🚀 Automatically fetch all available models from the API
- 🔄 Perform multiple rounds of speed testing for each model (default: 3 rounds)
- 📊 Metrics measured:
  - **First Token Latency**: Time from sending request to receiving the first token
  - **Reasoning Speed**: Support for reasoning/thinking chain output speed testing (e.g., DeepSeek)
  - **Token Input Speed**: Input tokens processed per second
  - **Token Output Speed**: Output tokens generated per second
- 📈 Calculate average values across multiple test rounds
- 🖥️ Both TUI and command-line output modes available
- 🔴 Real-time streaming output display during testing
- ⚡ Automatic handling of 429 rate limit errors

## Interface Preview

```
┌────────────────────────── LLM Speed Test ──────────────────────────┐
│ Status: Testing model-x (Round 2/3)                                │
├─────────────────────────────────────────────────────────────────────┤
│ Left: Speed Test Table                                              │
│   Model | Think Lat | Think T/s | Out Lat | Out T/s | Status       │
│   model-a | 150ms | 45.2 | 200ms | 38.5 | Done                     │
│   model-b | loading... | loading... | Testing...                   │
│                                                                     │
│ Right:                                                              │
│   Input Prompt (cyan)                                               │
│   Thinking/Reasoning (magenta) - Real-time reasoning output         │
│   Output (white) - Real-time final output                           │
├─────────────────────────────────────────────────────────────────────┤
│ ↑/k: Scroll Up | ↓/j: Scroll Down | ←/h/→/l: Select | q: Quit      │
└─────────────────────────────────────────────────────────────────────┘
```

## Installation

### Build from Source

```bash
git clone https://github.com/yourusername/llm-speed-test.git
cd llm-speed-test
cargo build --release
```

The compiled binary is located at `target/release/llm-speed-test`

### Prerequisites

- Rust 1.70+
- Cargo

## Usage

### Basic Usage

```bash
# Using command-line arguments
llm-speed-test --base-url "https://api.openai.com" --api-key "sk-xxx"

# Or using environment variables
export LLM_API_BASE_URL="https://api.openai.com"
export LLM_API_KEY="sk-xxx"
llm-speed-test
```

### Parameters

| Parameter | Short | Environment Variable | Default | Description |
|-----------|-------|---------------------|---------|-------------|
| `--base-url` | `-b` | `LLM_API_BASE_URL` | - | API base URL |
| `--api-key` | `-k` | `LLM_API_KEY` | - | API key |
| `--rounds` | `-r` | - | 3 | Number of test rounds |
| `--max-tokens` | `-m` | - | 256 | Maximum output tokens |
| `--timeout` | `-t` | - | 120 | Request timeout (seconds) |
| `--delay` | `-d` | - | 2 | Delay between requests (seconds) to avoid 429 errors |
| `--prompt-file` | `-p` | - | Built-in prompt | Custom test prompt file |
| `--no-tui` | - | - | false | Disable TUI, use command-line output |

### TUI Controls

- `↑` / `k`: Previous model
- `↓` / `j`: Next model
- `←` / `h`: Scroll left
- `→` / `l`: Scroll right
- `q`: Quit

### Examples

```bash
# Test local Ollama
llm-speed-test -b "http://localhost:11434" -k "ollama"

# Test OpenAI API with 5 rounds
llm-speed-test -b "https://api.openai.com" -k "sk-xxx" -r 5

# Use custom prompt file
llm-speed-test -b "https://api.openai.com" -k "sk-xxx" -p prompt.txt

# Command-line mode (no TUI)
llm-speed-test -b "https://api.openai.com" -k "sk-xxx" --no-tui

# Test DeepSeek and other models with reasoning chain
llm-speed-test -b "https://api.deepseek.com" -k "sk-xxx"
```

## Supported APIs

This tool is compatible with any OpenAI-compatible API:

- OpenAI API
- Azure OpenAI
- Ollama
- vLLM
- LocalAI
- LM Studio
- DeepSeek
- Other services compatible with OpenAI API format

## Output Explanation

Test results include the following metrics:

### Reasoning Metrics (Magenta)

- **Think Lat (First Reasoning Token Latency)**: In milliseconds (ms), latency for reasoning chain output to start
- **Think T/s (Reasoning Speed)**: In tokens/s, reasoning chain generation speed
- **Think Tok (Reasoning Tokens)**: Number of reasoning tokens output

### Output Metrics (Green)

- **Out Lat (First Output Token Latency)**: In milliseconds (ms), time from reasoning end to first output token
- **Out T/s (Output Speed)**: In tokens/s, final output generation speed
- **Out Tok (Output Tokens)**: Number of output tokens

### Other Metrics

- **Duration**: In seconds (s), total request duration
- **Status**: Test status (Pending/Testing/Done/FAILED)

## Notes

- Token counts are estimated and may differ from actual values
- Test in a stable network environment for accurate results
- Different API providers may have different rate limits, please follow their guidelines
- When encountering 429 errors, the program automatically retries (up to 3 times) and waits for the Retry-After duration
- Use `--delay` parameter to set request intervals to avoid triggering rate limits

## Tech Stack

- **Rust**: High performance, memory safety
- **Tokio**: Async runtime
- **Ratatui**: Terminal UI framework
- **Reqwest**: HTTP client (supports streaming responses)

## License

MIT License

## Contributing

Issues and Pull Requests are welcome!