mod github;
mod model;
mod tui;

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

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    let issue_ref: IssueRef = cli
        .issue
        .parse()
        .map_err(|e: String| anyhow::anyhow!(e))?;

    let token = std::env::var("GITHUB_TOKEN")
        .context("GITHUB_TOKEN environment variable not set. Set it with:\n  export GITHUB_TOKEN=ghp_your_token")?;

    let client = GitHubClient::new(token.clone());

    eprintln!("Fetching issue tree for {}...", issue_ref);

    let root = client
        .fetch_issue_tree(&issue_ref.owner, &issue_ref.repo, issue_ref.number)
        .await?;

    App::new(root, issue_ref, token).run()
}
