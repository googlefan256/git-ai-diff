use futures_util::StreamExt;

mod ai;
mod cli;
mod git;

async fn main_inner() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let args = cli::Args::parse();
    let mut changes = vec![];
    if args.untracked {
        changes.extend(git::Change::untracked_files(&args.cwd).await?);
    }
    if args.unstaged {
        changes.extend(git::Change::parse_git_diff(&args.cwd, false).await?);
    }
    if args.staged {
        changes.extend(git::Change::parse_git_diff(&args.cwd, true).await?);
    }
    changes.sort_by(|a, b| a.filename.extension().cmp(&b.filename.extension()));
    let changes_str = changes
        .iter()
        .filter_map(|c| c.string(args.max_changed_lines))
        .collect::<Vec<_>>()
        .join("\n\n")
        .trim()
        .to_string();
    if !args.hide_diff {
        println!("{}", changes_str);
    }
    if args.ai {
        if changes_str.is_empty() {
            anyhow::bail!("No changes to generate commit message for.");
        }
        let api_key = args
            .openai_api_key
            .expect("OpenAI API key is required when --ai is enabled.");
        let generator = ai::GenerateCommitMessage::new(
            changes_str,
            api_key,
            args.openai_api_model,
            args.openai_api_base,
            args.ai_system_prompt,
            args.ai_xml_formatter,
        )?;
        if args.openai_use_responses_endpoint {
            let msg = generator.responses_nostream().await?;
            println!("{}", msg);
        } else if args.openai_stream {
            let s = generator.completions_stream().await?;
            futures_util::pin_mut!(s);
            while let Some(item) = s.next().await {
                let message = item?;
                print!("{}", message);
            }
            println!();
        } else {
            let msg = generator.completions_nostream().await?;
            println!("{}", msg);
        }
    }
    Ok(())
}

#[tokio::main]
async fn main() {
    if let Err(err) = main_inner().await {
        eprintln!("Error: {:?}", err);
        std::process::exit(1);
    }
}
