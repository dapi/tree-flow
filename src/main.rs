mod github;
mod model;
mod tui;

use std::process::Command;

use anyhow::{Context, Result};
use clap::Parser;

use github::GitHubClient;
use model::IssueRef;
use tui::app::App;

#[derive(Parser)]
#[command(name = "tree-flow", about = "TUI for GitHub issue trees with stage tracking")]
struct Cli {
    /// Issue reference: owner/repo#42 or GitHub URL
    issue: String,
}

fn resolve_token() -> Option<String> {
    if let Ok(token) = std::env::var("GITHUB_TOKEN") {
        return Some(token);
    }

    let output = Command::new("gh")
        .args(["auth", "token"])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let token = String::from_utf8(output.stdout).ok()?.trim().to_string();
    if token.is_empty() {
        return None;
    }
    Some(token)
}

fn detect_repo_from_git() -> Option<(String, String)> {
    let output = Command::new("git")
        .args(["remote", "get-url", "origin"])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let url = String::from_utf8(output.stdout).ok()?.trim().to_string();

    // Parse SSH: git@github.com:owner/repo.git
    if let Some(path) = url.strip_prefix("git@github.com:") {
        let path = path.strip_suffix(".git").unwrap_or(path);
        let (owner, repo) = path.split_once('/')?;
        return Some((owner.to_string(), repo.to_string()));
    }

    // Parse HTTPS: https://github.com/owner/repo.git
    if let Some(path) = url
        .strip_prefix("https://github.com/")
        .or_else(|| url.strip_prefix("http://github.com/"))
    {
        let path = path.strip_suffix(".git").unwrap_or(path);
        let (owner, repo) = path.split_once('/')?;
        return Some((owner.to_string(), repo.to_string()));
    }

    None
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    let issue_ref: IssueRef = if let Ok(number) = cli.issue.parse::<u32>() {
        let (owner, repo) = detect_repo_from_git()
            .context("Cannot detect repository from git remote. Use owner/repo#N format.")?;
        IssueRef { owner, repo, number }
    } else {
        cli.issue
            .parse()
            .map_err(|e: String| anyhow::anyhow!(e))?
    };

    let token = resolve_token()
        .context("GitHub token not found. Either:\n  export GITHUB_TOKEN=ghp_your_token\n  or: gh auth login")?;

    let client = GitHubClient::new(token.clone());

    eprintln!("Fetching issue tree for {}...", issue_ref);

    let root = client
        .fetch_issue_tree(&issue_ref.owner, &issue_ref.repo, issue_ref.number)
        .await?;

    App::new(root, issue_ref, token).run()
}
