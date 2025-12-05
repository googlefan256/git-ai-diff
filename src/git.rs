use std::{path::PathBuf, process::Stdio};

use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
};

#[derive(Debug, Clone)]
pub enum ChangeInstruction {
    Modification,
    Removal,
    Addition,
}

impl core::fmt::Display for ChangeInstruction {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ChangeInstruction::Modification => write!(f, "Modified"),
            ChangeInstruction::Removal => write!(f, "Deleted"),
            ChangeInstruction::Addition => write!(f, "Created"),
        }
    }
}

fn should_be_binary(filename: &PathBuf) -> bool {
    if let Some(ext) = filename.extension() {
        match ext.to_str().unwrap_or("") {
            "png" | "jpg" | "jpeg" | "gif" | "bmp" | "pdf" | "exe" | "dll" | "class" | "jar"
            | "zip" | "tar" | "gz" | "mp3" | "mp4" | "avi" | "mov" | "svg" => {
                return true;
            }
            _ => {}
        }
    }
    false
}

fn should_short_diff(filename: &PathBuf) -> bool {
    if let Some(filename) = filename.file_name() {
        match filename.to_str().unwrap_or("") {
            "package-lock.json" | "pnpm-lock.yaml" | "go.sum" | "pom.xml" | "tokenizer.json" => {
                return true;
            }
            _ => {}
        }
    }
    if let Some(ext) = filename.extension() {
        match ext.to_str().unwrap_or("") {
            "lock" => {
                return true;
            }
            _ => {}
        }
    }
    false
}

#[derive(Debug, Clone)]
pub struct Change {
    pub filename: PathBuf,
    pub lines: Vec<(bool, String)>,
    pub instruction: ChangeInstruction,
}

impl Change {
    pub async fn parse_git_diff(cwd: &PathBuf, staged: bool) -> anyhow::Result<Vec<Self>> {
        let mut results: Vec<Self> = Vec::new();
        let mut current_file: Option<Self> = None;
        let mut child = Command::new("git")
            .args(&if staged {
                vec!["diff", "--cached", "-U0"]
            } else {
                vec!["diff", "-U0"]
            })
            .current_dir(cwd)
            .stdout(Stdio::piped())
            .spawn()?;
        let mut reader = BufReader::new(child.stdout.take().ok_or(anyhow::anyhow!(
            "Failed to capture standard output of git diff"
        ))?)
        .lines();
        while let Some(line) = reader.next_line().await.unwrap_or(None) {
            if line.starts_with("diff --git") {
                if let Some(file_data) = current_file.take() {
                    results.push(file_data);
                }

                if let Some(path_part) = line.split_whitespace().last() {
                    let clean_filename = if path_part.starts_with("b/") {
                        &path_part[2..]
                    } else if path_part.starts_with("a/") {
                        &path_part[2..]
                    } else {
                        path_part
                    };

                    current_file = Some(Self {
                        filename: cwd.join(clean_filename.to_string()),
                        lines: Vec::new(),
                        instruction: ChangeInstruction::Modification,
                    });
                }
                continue;
            }
            if line.starts_with("deleted file") {
                if let Some(file_data) = current_file.as_mut() {
                    file_data.instruction = ChangeInstruction::Removal;
                }
                continue;
            }
            if line.starts_with("new file") {
                if let Some(file_data) = current_file.as_mut() {
                    file_data.instruction = ChangeInstruction::Addition;
                }
                continue;
            }
            if line.starts_with("index")
                || line.starts_with("new file")
                || line.starts_with("deleted file")
                || line.starts_with("Binary files")
                || line.starts_with("+++")
                || line.starts_with("---")
            {
                continue;
            }

            if let Some(data) = current_file.as_mut() {
                if let Some(content) = line.strip_prefix('+') {
                    data.lines.push((true, content.to_string()));
                } else if let Some(content) = line.strip_prefix('-') {
                    data.lines.push((false, content.to_string()));
                }
            }
        }
        if let Some(file_data) = current_file {
            results.push(file_data);
        }

        Ok(results)
    }

    pub async fn untracked_files(cwd: &PathBuf) -> anyhow::Result<Vec<Self>> {
        let mut child = Command::new("git")
            .args(&["ls-files", "--others", "--exclude-standard"])
            .current_dir(cwd)
            .stdout(Stdio::piped())
            .spawn()?;
        let mut reader = BufReader::new(child.stdout.take().ok_or(anyhow::anyhow!(
            "Failed to capture standard output of git ls-files"
        ))?)
        .lines();
        let mut files = Vec::new();
        while let Some(line) = reader.next_line().await.unwrap_or(None) {
            let filename = cwd.join(line);
            files.push(async move {
                anyhow::Ok(Self {
                    lines: String::from_utf8(tokio::fs::read(&filename).await?)
                        .unwrap_or_default()
                        .trim()
                        .split('\n')
                        .map(|line| (true, line.to_string()))
                        .collect(),
                    filename,
                    instruction: ChangeInstruction::Addition,
                })
            });
        }
        let results = futures_util::future::try_join_all(files).await?;
        Ok(results)
    }
    pub fn string(&self, max_lines: usize) -> Option<String> {
        let mut result = Vec::new();
        if self.lines.is_empty() && matches!(self.instruction, ChangeInstruction::Modification) {
            return None;
        }
        result.push(format!(
            "{} file {}",
            self.instruction,
            self.filename.display()
        ));
        if should_be_binary(&self.filename) {
            result.push("(Binary file change)".to_string());
        } else if self.lines.is_empty() {
            result.push("(No line changes)".to_string());
        } else if should_short_diff(&self.filename) {
            let mut additions = 0;
            let mut deletions = 0;
            for (is_addition, _) in &self.lines {
                if *is_addition {
                    additions += 1;
                } else {
                    deletions += 1;
                }
            }
            result.push(format!("(+{} lines, -{} lines)", additions, deletions));
        } else if max_lines > 0 && self.lines.len() > max_lines {
            let mod_lines = self
                .lines
                .iter()
                .filter_map(|(is_addition, line)| {
                    if line.is_empty() {
                        None
                    } else {
                        Some((*is_addition, line.trim().to_string()))
                    }
                })
                .collect::<Vec<_>>();
            if mod_lines.len() > max_lines {
                for (is_addition, line) in mod_lines.iter().take(max_lines) {
                    if *is_addition {
                        result.push(format!("+ {}", line));
                    } else {
                        result.push(format!("- {}", line));
                    }
                }
                result.push(format!(
                    "... (truncated, total {} changed lines)",
                    self.lines.len()
                ));
            } else {
                for (is_addition, line) in mod_lines {
                    if is_addition {
                        result.push(format!("+ {}", line));
                    } else {
                        result.push(format!("- {}", line));
                    }
                }
            }
        } else {
            for (is_addition, line) in &self.lines {
                if *is_addition {
                    result.push(format!("+ {}", line));
                } else {
                    result.push(format!("- {}", line));
                }
            }
        }
        Some(result.join("\n"))
    }
}
