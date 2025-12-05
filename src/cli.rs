use std::path::PathBuf;

#[derive(clap::Parser, Debug)]
pub struct Args {
    /// Show untracked files
    #[clap(long, default_value_t = false)]
    pub untracked: bool,
    // Show unstaged changes
    #[clap(long, default_value_t = false)]
    pub unstaged: bool,
    /// Show staged changes
    #[clap(long, default_value_t = false)]
    pub staged: bool,
    /// Current working directory
    #[clap(long, default_value = ".", value_parser=clap::value_parser!(PathBuf))]
    pub cwd: PathBuf,
    /// Maximum number of changed lines to display per file
    #[clap(long, default_value_t = 10)]
    pub max_changed_lines: usize,
    /// Enable ai commit message
    #[clap(long, default_value_t = false)]
    pub ai: bool,
    /// OpenAI API key
    #[clap(long, env = "OPENAI_API_KEY")]
    pub openai_api_key: Option<String>,
    /// OpenAI model to use
    #[clap(long, default_value = "gpt-3.5-turbo", env = "OPENAI_API_MODEL")]
    pub openai_api_model: String,
    /// OpenAI API base URL
    #[clap(
        long,
        default_value = "https://api.openai.com/v1/",
        env = "OPENAI_API_BASE"
    )]
    pub openai_api_base: String,
    /// Use responses api endpoint
    #[clap(long, default_value_t = false)]
    pub openai_use_responses_endpoint: bool,
    /// Stream OpenAI responses
    #[clap(long, default_value_t = false)]
    pub openai_stream: bool,
    /// AI system prompt
    #[clap(
        long,
        default_value = "You are a helpful assistant that generates concise and clear git commit messages based on the provided git diffs."
    )]
    pub ai_system_prompt: String,
    /// Hide diff output
    #[clap(long, default_value_t = false)]
    pub hide_diff: bool,
    /// XML formatter for AI output. Ignored for streaming mode.
    #[clap(long)]
    pub ai_xml_formatter: Option<String>,
}

impl Args {
    pub fn parse() -> Self {
        let args: Self = clap::Parser::parse();
        if !args.untracked && !args.unstaged && !args.staged {
            panic!("At least one of --untracked, --unstaged, or --staged must be specified.");
        }
        if args.ai {
            if args.openai_api_key.is_none() {
                panic!(
                    "--openai-api-key must be provided when --ai is enabled, or set the OPENAI_API_KEY environment variable."
                );
            }
            if args.openai_use_responses_endpoint && args.openai_stream {
                panic!("--openai-stream cannot be used with --openai-use-responses-endpoint yet.");
            }
        }
        args
    }
}
