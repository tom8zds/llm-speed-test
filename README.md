# LLM Speed Test

[English](README_EN.md) | 中文

一个 Rust 编写的 TUI (Terminal User Interface) 程序，用于测试 OpenAI 兼容 API 的模型速度。

## 功能特性

- 🚀 自动获取 API 提供的所有可用模型
- 🔄 对每个模型进行多轮速度测试（默认 3 轮）
- 📊 测量指标：
  - **首 Token 延迟**: 从发送请求到收到第一个 token 的时间
  - **思维链速度**: 支持带推理模型的思维链输出速度测试（如 DeepSeek）
  - **Token 输入速度**: 每秒处理的输入 token 数
  - **Token 输出速度**: 每秒生成的输出 token 数
- 📈 计算多轮测试的平均值
- 🖥️ 提供 TUI 和命令行两种输出模式
- 🔴 流式输出实时显示测试过程
- ⚡ 自动处理 429 速率限制错误

## 界面展示

```
┌────────────────────────── LLM Speed Test ──────────────────────────┐
│ Status: Testing model-x (Round 2/3)                                │
├─────────────────────────────────────────────────────────────────────┤
│ 左侧: 测速表格                                                       │
│   Model | Think Lat | Think T/s | Out Lat | Out T/s | Status       │
│   model-a | 150ms | 45.2 | 200ms | 38.5 | Done                     │
│   model-b | loading... | loading... | Testing...                   │
│                                                                     │
│ 右侧:                                                               │
│   Input Prompt (青色)                                               │
│   Thinking/Reasoning (紫色) - 实时思维链输出                         │
│   Output (白色) - 实时最终输出                                       │
├─────────────────────────────────────────────────────────────────────┤
│ ↑/k: Scroll Up | ↓/j: Scroll Down | ←/h/→/l: Select | q: Quit      │
└─────────────────────────────────────────────────────────────────────┘
```

## 安装

### 从源码编译

```bash
git clone https://github.com/yourusername/llm-speed-test.git
cd llm-speed-test
cargo build --release
```

编译后的二进制文件位于 `target/release/llm-speed-test`

### 前置要求

- Rust 1.70+ 
- Cargo

## 使用方法

### 基本用法

```bash
# 使用命令行参数
llm-speed-test --base-url "https://api.openai.com" --api-key "sk-xxx"

# 或使用环境变量
export LLM_API_BASE_URL="https://api.openai.com"
export LLM_API_KEY="sk-xxx"
llm-speed-test
```

### 参数说明

| 参数 | 短参数 | 环境变量 | 默认值 | 说明 |
|------|--------|----------|--------|------|
| `--base-url` | `-b` | `LLM_API_BASE_URL` | - | API 基础地址 |
| `--api-key` | `-k` | `LLM_API_KEY` | - | API 密钥 |
| `--rounds` | `-r` | - | 3 | 测试轮数 |
| `--max-tokens` | `-m` | - | 256 | 最大输出 token 数 |
| `--timeout` | `-t` | - | 120 | 请求超时时间（秒） |
| `--delay` | `-d` | - | 2 | 请求间隔时间（秒），避免 429 错误 |
| `--prompt-file` | `-p` | - | 内置提示词 | 自定义测试提示词文件 |
| `--no-tui` | - | - | false | 禁用 TUI，使用命令行输出 |

### TUI 操作

- `↑` / `k`: 上一个模型
- `↓` / `j`: 下一个模型
- `←` / `h`: 向左滚动
- `→` / `l`: 向右滚动
- `q`: 退出

### 示例

```bash
# 测试本地 Ollama
llm-speed-test -b "http://localhost:11434" -k "ollama"

# 测试 OpenAI API，使用 5 轮测试
llm-speed-test -b "https://api.openai.com" -k "sk-xxx" -r 5

# 使用自定义提示词文件
llm-speed-test -b "https://api.openai.com" -k "sk-xxx" -p prompt.txt

# 纯命令行模式（无 TUI）
llm-speed-test -b "https://api.openai.com" -k "sk-xxx" --no-tui

# 测试 DeepSeek 等带思维链的模型
llm-speed-test -b "https://api.deepseek.com" -k "sk-xxx"
```

## 支持的 API

该工具兼容任何 OpenAI 兼容的 API：

- OpenAI API
- Azure OpenAI
- Ollama
- vLLM
- LocalAI
- LM Studio
- DeepSeek
- 其他兼容 OpenAI API 格式的服务

## 输出说明

测试结果包含以下指标：

### 思维链指标（紫色显示）

- **Think Lat (首思维 Token 延迟)**: 单位为毫秒 (ms)，表示模型开始思维链输出的延迟
- **Think T/s (思维速度)**: 单位为 tokens/s，表示思维链生成速度
- **Think Tok (思维 Token 数)**: 思维链输出的 token 数量

### 输出指标（绿色显示）

- **Out Lat (首输出 Token 延迟)**: 单位为毫秒 (ms)，从思维链结束到首个输出 token 的时间
- **Out T/s (输出速度)**: 单位为 tokens/s，表示最终输出生成速度
- **Out Tok (输出 Token 数)**: 最终输出的 token 数量

### 其他指标

- **Duration (总时长)**: 单位为秒 (s)，表示整个请求的耗时
- **Status**: 测试状态（Pending/Testing/Done/FAILED）

## 注意事项

- Token 数量使用估算方法，可能与实际值有偏差
- 建议在网络稳定的环境下测试以获得准确结果
- 不同 API 提供商可能有不同的速率限制，请遵守相关规定
- 遇到 429 错误时，程序会自动重试（最多 3 次），并等待 Retry-After 指定的时间
- 可使用 `--delay` 参数设置请求间隔，避免触发速率限制

## 技术栈

- **Rust**: 高性能、内存安全
- **Tokio**: 异步运行时
- **Ratatui**: Terminal UI 框架
- **Reqwest**: HTTP 客户端（支持流式响应）

## 许可证

MIT License

## 贡献

欢迎提交 Issue 和 Pull Request！