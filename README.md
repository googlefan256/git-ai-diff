# git-ai-diff

**AI-Assisted Git Commit Message Generator**

Writing clear and concise commit messages can sometimes be challenging. `git-ai-diff` is a command-line tool designed to assist you in this process. It analyzes your git diffs and uses AI to suggest appropriate commit messages, acting as a helpful pair programmer to streamline your workflow.

## Features

-   **AI Integration**: Utilizes OpenAI (or compatible APIs) to understand your code changes and generate relevant commit messages.
-   **Flexible Diff Inspection**: Allows you to easily inspect staged, unstaged, and untracked files.
-   **Customizable**: You can provide your own system prompts and define the output format to suit your project's conventions.
-   **Performance**: Built with Rust, ensuring fast and reliable operation.
-   **Streaming Support**: Supports streaming responses for real-time feedback.

## Installation

You can run `git-ai-diff` directly using Cargo:

```bash
cargo run --release -- --help
```

Alternatively, you can install it locally if you have Rust installed:

```bash
cargo install --path .
```

## Usage

### Basic Usage

To view changes in your current working directory, simply run:

```bash
cargo run -- --unstaged
```

### AI-Assisted Generation

To use the AI features, you will need an OpenAI API key. You can provide this key as a command-line argument or set it as an environment variable named `OPENAI_API_KEY`.

```bash
export OPENAI_API_KEY="your-secret-key"
cargo run -- --ai --unstaged
```

### Advanced Configuration Example

The following example demonstrates how to configure the tool for more specific requirements. This command connects to a local LLM server, uses a specific model, and applies a custom system prompt to enforce a commit message convention:

```bash
cargo run -- \
  --ai \
  --openai-api-base http://localhost:8000/v1/ \
  --openai-api-model gpt-oss-20b \
  --openai-api-key hello \
  --ai-system-prompt "You are a helpful assistant that generates concise and clear git commit messages based on the provided git diffs. Output commit message format should be: <commit_type>feat|refactor|fix|docs|style</commit_type><commit_message>One line short description under 30 letters</commit_message>" \
  --unstaged \
  --ai-xml-formatter "{% commit_type %}: {% commit_message %}" \
  --hide-diff
```

**Explanation of Flags:**

-   `--ai`: Enables the AI generation feature.
-   `--openai-api-base`: Specifies a custom API endpoint (useful for local LLMs).
-   `--openai-api-model`: Selects the model to be used.
-   `--ai-system-prompt`: Defines the instructions for the AI, including formatting rules.
-   `--ai-xml-formatter`: A template to parse and format the AI's output for the terminal.
-   `--hide-diff`: Suppresses the raw diff output, displaying only the generated message.

## Configuration Reference

| Flag | Description | Default |
| :--- | :--- | :--- |
| `--untracked` | Show untracked files | `false` |
| `--unstaged` | Show unstaged changes | `false` |
| `--staged` | Show staged changes | `false` |
| `--cwd` | Set the current working directory | `.` |
| `--max-changed-lines` | Max lines to display per file | `10` |
| `--ai` | Enable AI commit message generation | `false` |
| `--openai-api-key` | Your OpenAI API Key | `$OPENAI_API_KEY` |
| `--openai-api-model` | Model name (e.g., `gpt-4`, `gpt-3.5-turbo`) | `gpt-3.5-turbo` |
| `--openai-api-base` | Base URL for the API | `https://api.openai.com/v1/` |
| `--openai-stream` | Stream the response to the console | `false` |
| `--ai-system-prompt` | Custom instruction for the AI | (See built-in default) |
| `--ai-xml-formatter` | Template string to format XML output | `None` |
| `--hide-diff` | Suppress the printing of the diff | `false` |

---

We hope this tool helps improve your development experience.
