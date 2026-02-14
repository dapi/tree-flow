# tree-flow Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Build a terminal utility that displays GitHub issue trees with stage indicators as an interactive TUI.

**Architecture:** CLI parses issue reference → GitHub GraphQL client fetches sub-issues tree → model layer resolves stages from labels → ratatui TUI renders interactive tree with `tui-tree-widget`. Read-only: no mutations to GitHub.

**Tech Stack:** Rust, ratatui + crossterm, tui-tree-widget, reqwest, tokio, clap, serde, open crate

**Design doc:** `docs/plans/2026-02-15-tree-flow-design.md`

---

### Task 1: Project scaffold and dependencies

**Files:**
- Create: `Cargo.toml`
- Create: `src/main.rs`
- Create: `.gitignore`

**Step 1: Create Cargo.toml**

```toml
[package]
name = "tree-flow"
version = "0.1.0"
edition = "2021"
description = "TUI for visualizing GitHub issue trees with stage tracking"

[dependencies]
clap = { version = "4", features = ["derive"] }
reqwest = { version = "0.12", features = ["json"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tokio = { version = "1", features = ["full"] }
ratatui = "0.29"
crossterm = "0.28"
tui-tree-widget = "0.22"
open = "5"
anyhow = "1"
```

**Step 2: Create .gitignore**

```
/target
```

**Step 3: Create minimal main.rs**

```rust
fn main() {
    println!("tree-flow");
}
```

**Step 4: Verify it compiles**

Run: `cargo build`
Expected: Compiles successfully (dependencies download)

**Step 5: Commit**

```bash
git add Cargo.toml Cargo.lock src/main.rs .gitignore
git commit -m "feat: scaffold project with dependencies"
```

---

### Task 2: IssueRef parsing — model + tests

**Files:**
- Create: `src/model/mod.rs`
- Create: `src/model/issue_ref.rs`
- Modify: `src/main.rs` (add `mod model;`)

**Step 1: Write failing tests for IssueRef::from_str**

Create `src/model/issue_ref.rs`:

```rust
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq)]
pub struct IssueRef {
    pub owner: String,
    pub repo: String,
    pub number: u32,
}

impl IssueRef {
    pub fn url(&self) -> String {
        format!(
            "https://github.com/{}/{}/issues/{}",
            self.owner, self.repo, self.number
        )
    }
}

impl FromStr for IssueRef {
    type Err = String;

    fn from_str(_s: &str) -> Result<Self, Self::Err> {
        todo!()
    }
}

impl std::fmt::Display for IssueRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}#{}", self.owner, self.repo, self.number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_owner_repo_hash_number() {
        let r: IssueRef = "octocat/hello-world#42".parse().unwrap();
        assert_eq!(r.owner, "octocat");
        assert_eq!(r.repo, "hello-world");
        assert_eq!(r.number, 42);
    }

    #[test]
    fn parse_github_url() {
        let r: IssueRef = "https://github.com/octocat/hello-world/issues/42"
            .parse()
            .unwrap();
        assert_eq!(r.owner, "octocat");
        assert_eq!(r.repo, "hello-world");
        assert_eq!(r.number, 42);
    }

    #[test]
    fn parse_bare_number_fails() {
        // Bare number requires git remote context — not handled in FromStr
        assert!("42".parse::<IssueRef>().is_err());
    }

    #[test]
    fn parse_invalid_format() {
        assert!("not-valid".parse::<IssueRef>().is_err());
        assert!("owner/repo".parse::<IssueRef>().is_err());
        assert!("owner/repo#abc".parse::<IssueRef>().is_err());
    }

    #[test]
    fn url_generation() {
        let r = IssueRef {
            owner: "octocat".into(),
            repo: "hello-world".into(),
            number: 42,
        };
        assert_eq!(r.url(), "https://github.com/octocat/hello-world/issues/42");
    }
}
```

Create `src/model/mod.rs`:

```rust
pub mod issue_ref;

pub use issue_ref::IssueRef;
```

Update `src/main.rs`:

```rust
mod model;

fn main() {
    println!("tree-flow");
}
```

**Step 2: Run tests to verify they fail**

Run: `cargo test -- model::issue_ref`
Expected: FAIL — `not yet implemented`

**Step 3: Implement FromStr for IssueRef**

Replace the `todo!()` in `from_str`:

```rust
impl FromStr for IssueRef {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        // Try GitHub URL format: https://github.com/owner/repo/issues/42
        if let Some(path) = s
            .strip_prefix("https://github.com/")
            .or_else(|| s.strip_prefix("http://github.com/"))
        {
            let parts: Vec<&str> = path.split('/').collect();
            if parts.len() >= 4 && parts[2] == "issues" {
                let number = parts[3]
                    .parse::<u32>()
                    .map_err(|_| format!("Invalid issue number: {}", parts[3]))?;
                return Ok(IssueRef {
                    owner: parts[0].to_string(),
                    repo: parts[1].to_string(),
                    number,
                });
            }
            return Err(format!("Invalid GitHub URL: {}", s));
        }

        // Try owner/repo#number format
        if let Some((repo_part, num_str)) = s.split_once('#') {
            let number = num_str
                .parse::<u32>()
                .map_err(|_| format!("Invalid issue number: {}", num_str))?;
            if let Some((owner, repo)) = repo_part.split_once('/') {
                if !owner.is_empty() && !repo.is_empty() {
                    return Ok(IssueRef {
                        owner: owner.to_string(),
                        repo: repo.to_string(),
                        number,
                    });
                }
            }
        }

        Err(format!(
            "Invalid issue reference: '{}'. Expected: owner/repo#42 or GitHub URL",
            s
        ))
    }
}
```

**Step 4: Run tests to verify they pass**

Run: `cargo test -- model::issue_ref`
Expected: All 5 tests PASS

**Step 5: Commit**

```bash
git add src/model/
git commit -m "feat: add IssueRef parsing with owner/repo#num and URL formats"
```

---

### Task 3: Stage model — enum + label resolution

**Files:**
- Create: `src/model/stage.rs`
- Modify: `src/model/mod.rs` (add `pub mod stage;`)

**Step 1: Write failing tests for Stage resolution**

Create `src/model/stage.rs`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageKind {
    Spec,
    Arch,
    Plan,
    Impl,
    Review,
}

impl StageKind {
    pub const ALL: [StageKind; 5] = [
        StageKind::Spec,
        StageKind::Arch,
        StageKind::Plan,
        StageKind::Impl,
        StageKind::Review,
    ];

    pub fn label_prefix(&self) -> &'static str {
        match self {
            StageKind::Spec => "stage:spec",
            StageKind::Arch => "stage:arch",
            StageKind::Plan => "stage:plan",
            StageKind::Impl => "stage:impl",
            StageKind::Review => "stage:review",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageStatus {
    NotStarted,
    InProgress,
    Done,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stages([StageStatus; 5]);

impl Stages {
    pub fn from_labels(labels: &[String]) -> Self {
        todo!()
    }

    pub fn get(&self, kind: StageKind) -> StageStatus {
        self.0[kind as usize]
    }

    pub fn as_slice(&self) -> &[StageStatus; 5] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_labels_means_all_not_started() {
        let stages = Stages::from_labels(&[]);
        for kind in StageKind::ALL {
            assert_eq!(stages.get(kind), StageStatus::NotStarted);
        }
    }

    #[test]
    fn wip_label_means_in_progress() {
        let labels = vec!["stage:spec:wip".to_string()];
        let stages = Stages::from_labels(&labels);
        assert_eq!(stages.get(StageKind::Spec), StageStatus::InProgress);
        assert_eq!(stages.get(StageKind::Arch), StageStatus::NotStarted);
    }

    #[test]
    fn done_label_means_done() {
        let labels = vec![
            "stage:spec:done".to_string(),
            "stage:arch:done".to_string(),
        ];
        let stages = Stages::from_labels(&labels);
        assert_eq!(stages.get(StageKind::Spec), StageStatus::Done);
        assert_eq!(stages.get(StageKind::Arch), StageStatus::Done);
        assert_eq!(stages.get(StageKind::Plan), StageStatus::NotStarted);
    }

    #[test]
    fn done_overrides_wip() {
        let labels = vec![
            "stage:impl:wip".to_string(),
            "stage:impl:done".to_string(),
        ];
        let stages = Stages::from_labels(&labels);
        assert_eq!(stages.get(StageKind::Impl), StageStatus::Done);
    }

    #[test]
    fn mixed_stages() {
        let labels = vec![
            "stage:spec:done".to_string(),
            "stage:arch:done".to_string(),
            "stage:plan:wip".to_string(),
            "bug".to_string(),           // unrelated label, ignored
            "enhancement".to_string(),   // unrelated label, ignored
        ];
        let stages = Stages::from_labels(&labels);
        assert_eq!(stages.get(StageKind::Spec), StageStatus::Done);
        assert_eq!(stages.get(StageKind::Arch), StageStatus::Done);
        assert_eq!(stages.get(StageKind::Plan), StageStatus::InProgress);
        assert_eq!(stages.get(StageKind::Impl), StageStatus::NotStarted);
        assert_eq!(stages.get(StageKind::Review), StageStatus::NotStarted);
    }
}
```

Update `src/model/mod.rs`:

```rust
pub mod issue_ref;
pub mod stage;

pub use issue_ref::IssueRef;
pub use stage::{StageKind, StageStatus, Stages};
```

**Step 2: Run tests to verify they fail**

Run: `cargo test -- model::stage`
Expected: FAIL — `not yet implemented`

**Step 3: Implement Stages::from_labels**

Replace `todo!()`:

```rust
impl Stages {
    pub fn from_labels(labels: &[String]) -> Self {
        let mut statuses = [StageStatus::NotStarted; 5];

        for (i, kind) in StageKind::ALL.iter().enumerate() {
            let prefix = kind.label_prefix();
            let done_label = format!("{}:done", prefix);
            let wip_label = format!("{}:wip", prefix);

            if labels.iter().any(|l| l == &done_label) {
                statuses[i] = StageStatus::Done;
            } else if labels.iter().any(|l| l == &wip_label) {
                statuses[i] = StageStatus::InProgress;
            }
        }

        Stages(statuses)
    }
}
```

**Step 4: Run tests to verify they pass**

Run: `cargo test -- model::stage`
Expected: All 5 tests PASS

**Step 5: Commit**

```bash
git add src/model/stage.rs src/model/mod.rs
git commit -m "feat: add Stage model with label-based status resolution"
```

---

### Task 4: IssueNode tree model

**Files:**
- Create: `src/model/tree.rs`
- Modify: `src/model/mod.rs` (add `pub mod tree;`)

**Step 1: Define IssueNode and write tests**

Create `src/model/tree.rs`:

```rust
use super::stage::Stages;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssueState {
    Open,
    Closed,
}

#[derive(Debug, Clone)]
pub struct IssueNode {
    pub number: u32,
    pub title: String,
    pub state: IssueState,
    pub url: String,
    pub stages: Stages,
    pub children: Vec<IssueNode>,
}

impl IssueNode {
    pub fn total_count(&self) -> usize {
        1 + self.children.iter().map(|c| c.total_count()).count()
    }

    /// Flatten the tree into a list of (depth, &IssueNode)
    pub fn flatten(&self) -> Vec<(usize, &IssueNode)> {
        let mut result = vec![(0, self)];
        self.flatten_inner(1, &mut result);
        result
    }

    fn flatten_inner<'a>(&'a self, depth: usize, result: &mut Vec<(usize, &'a IssueNode)>) {
        for child in &self.children {
            result.push((depth, child));
            child.flatten_inner(depth + 1, result);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::stage::Stages;

    fn leaf(number: u32) -> IssueNode {
        IssueNode {
            number,
            title: format!("Issue #{}", number),
            state: IssueState::Open,
            url: format!("https://github.com/test/repo/issues/{}", number),
            stages: Stages::from_labels(&[]),
            children: vec![],
        }
    }

    #[test]
    fn flatten_single_node() {
        let node = leaf(1);
        let flat = node.flatten();
        assert_eq!(flat.len(), 1);
        assert_eq!(flat[0].0, 0); // depth
        assert_eq!(flat[0].1.number, 1);
    }

    #[test]
    fn flatten_tree() {
        let tree = IssueNode {
            children: vec![leaf(2), IssueNode {
                children: vec![leaf(4)],
                ..leaf(3)
            }],
            ..leaf(1)
        };

        let flat = tree.flatten();
        assert_eq!(flat.len(), 4);
        assert_eq!((flat[0].0, flat[0].1.number), (0, 1));
        assert_eq!((flat[1].0, flat[1].1.number), (1, 2));
        assert_eq!((flat[2].0, flat[2].1.number), (1, 3));
        assert_eq!((flat[3].0, flat[3].1.number), (2, 4));
    }
}
```

Update `src/model/mod.rs`:

```rust
pub mod issue_ref;
pub mod stage;
pub mod tree;

pub use issue_ref::IssueRef;
pub use stage::{StageKind, StageStatus, Stages};
pub use tree::{IssueNode, IssueState};
```

**Step 2: Run tests**

Run: `cargo test -- model::tree`
Expected: All tests PASS (this is a data structure, tests are straightforward)

**Step 3: Commit**

```bash
git add src/model/tree.rs src/model/mod.rs
git commit -m "feat: add IssueNode tree model with flatten utility"
```

---

### Task 5: GitHub GraphQL client — query + response parsing

**Files:**
- Create: `src/github/mod.rs`
- Create: `src/github/client.rs`
- Create: `src/github/query.rs`
- Create: `src/github/types.rs`
- Modify: `src/main.rs` (add `mod github;`)

**Step 1: Define GraphQL response types with serde**

Create `src/github/types.rs`:

```rust
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct GraphQLResponse {
    pub data: Option<QueryData>,
    pub errors: Option<Vec<GraphQLError>>,
}

#[derive(Debug, Deserialize)]
pub struct GraphQLError {
    pub message: String,
}

#[derive(Debug, Deserialize)]
pub struct QueryData {
    pub repository: Option<RepositoryData>,
}

#[derive(Debug, Deserialize)]
pub struct RepositoryData {
    pub issue: Option<IssueData>,
}

/// Recursive issue structure — 4 levels deep max
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueData {
    pub number: u32,
    pub title: String,
    pub state: String,
    pub url: String,
    pub labels: LabelConnection,
    pub sub_issues: Option<SubIssueConnection>,
}

#[derive(Debug, Deserialize)]
pub struct LabelConnection {
    pub nodes: Vec<LabelNode>,
}

#[derive(Debug, Deserialize)]
pub struct LabelNode {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct SubIssueConnection {
    pub nodes: Vec<IssueData>,
}
```

**Step 2: Define the GraphQL query**

Create `src/github/query.rs`:

```rust
/// Build the GraphQL query for fetching an issue tree.
/// Fixed at 4 levels of sub-issue nesting (GraphQL has no recursion).
pub fn issue_tree_query() -> &'static str {
    r#"
query($owner: String!, $repo: String!, $number: Int!) {
  repository(owner: $owner, name: $repo) {
    issue(number: $number) {
      ...IssueFields
      subIssues(first: 50) {
        nodes {
          ...IssueFields
          subIssues(first: 50) {
            nodes {
              ...IssueFields
              subIssues(first: 50) {
                nodes {
                  ...IssueFields
                }
              }
            }
          }
        }
      }
    }
  }
}

fragment IssueFields on Issue {
  number
  title
  state
  url
  labels(first: 20) {
    nodes { name }
  }
}
"#
}
```

**Step 3: Write the client with conversion to model**

Create `src/github/client.rs`:

```rust
use anyhow::{bail, Context, Result};
use reqwest::Client;
use serde_json::json;

use super::query::issue_tree_query;
use super::types::{GraphQLResponse, IssueData};
use crate::model::{IssueNode, IssueState, Stages};

pub struct GitHubClient {
    client: Client,
    token: String,
}

impl GitHubClient {
    pub fn new(token: String) -> Self {
        Self {
            client: Client::new(),
            token,
        }
    }

    pub async fn fetch_issue_tree(
        &self,
        owner: &str,
        repo: &str,
        number: u32,
    ) -> Result<IssueNode> {
        let body = json!({
            "query": issue_tree_query(),
            "variables": {
                "owner": owner,
                "repo": repo,
                "number": number
            }
        });

        let response = self
            .client
            .post("https://api.github.com/graphql")
            .bearer_auth(&self.token)
            .header("GraphQL-Features", "sub_issues")
            .header("User-Agent", "tree-flow")
            .json(&body)
            .send()
            .await
            .context("Failed to send request to GitHub API")?;

        let status = response.status();
        if !status.is_success() {
            let text = response.text().await.unwrap_or_default();
            bail!("GitHub API returned {}: {}", status, text);
        }

        let gql_response: GraphQLResponse = response
            .json()
            .await
            .context("Failed to parse GitHub API response")?;

        if let Some(errors) = gql_response.errors {
            let msgs: Vec<_> = errors.iter().map(|e| e.message.as_str()).collect();
            bail!("GitHub GraphQL errors: {}", msgs.join(", "));
        }

        let issue_data = gql_response
            .data
            .and_then(|d| d.repository)
            .and_then(|r| r.issue)
            .context("Issue not found")?;

        Ok(convert_issue(issue_data))
    }
}

fn convert_issue(data: IssueData) -> IssueNode {
    let labels: Vec<String> = data.labels.nodes.iter().map(|l| l.name.clone()).collect();

    let children = data
        .sub_issues
        .map(|si| si.nodes.into_iter().map(convert_issue).collect())
        .unwrap_or_default();

    IssueNode {
        number: data.number,
        title: data.title,
        state: match data.state.as_str() {
            "CLOSED" => IssueState::Closed,
            _ => IssueState::Open,
        },
        url: data.url,
        stages: Stages::from_labels(&labels),
        children,
    }
}
```

Create `src/github/mod.rs`:

```rust
pub mod client;
pub mod query;
mod types;

pub use client::GitHubClient;
```

Update `src/main.rs`:

```rust
mod github;
mod model;

fn main() {
    println!("tree-flow");
}
```

**Step 4: Write a unit test for convert_issue**

Add to `src/github/client.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::types::*;
    use crate::model::stage::{StageKind, StageStatus};

    fn make_issue(number: u32, labels: Vec<&str>, children: Vec<IssueData>) -> IssueData {
        IssueData {
            number,
            title: format!("Issue #{}", number),
            state: "OPEN".to_string(),
            url: format!("https://github.com/test/repo/issues/{}", number),
            labels: LabelConnection {
                nodes: labels.into_iter().map(|l| LabelNode { name: l.to_string() }).collect(),
            },
            sub_issues: if children.is_empty() {
                None
            } else {
                Some(SubIssueConnection { nodes: children })
            },
        }
    }

    #[test]
    fn convert_issue_parses_labels_to_stages() {
        let data = make_issue(42, vec!["stage:spec:done", "stage:arch:wip"], vec![]);
        let node = convert_issue(data);
        assert_eq!(node.number, 42);
        assert_eq!(node.stages.get(StageKind::Spec), StageStatus::Done);
        assert_eq!(node.stages.get(StageKind::Arch), StageStatus::InProgress);
        assert_eq!(node.stages.get(StageKind::Plan), StageStatus::NotStarted);
    }

    #[test]
    fn convert_issue_preserves_children() {
        let data = make_issue(
            1,
            vec![],
            vec![make_issue(2, vec![], vec![]), make_issue(3, vec![], vec![])],
        );
        let node = convert_issue(data);
        assert_eq!(node.children.len(), 2);
        assert_eq!(node.children[0].number, 2);
        assert_eq!(node.children[1].number, 3);
    }

    #[test]
    fn convert_issue_closed_state() {
        let mut data = make_issue(1, vec![], vec![]);
        data.state = "CLOSED".to_string();
        let node = convert_issue(data);
        assert_eq!(node.state, IssueState::Closed);
    }
}
```

**Step 5: Run tests**

Run: `cargo test -- github`
Expected: All 3 tests PASS

**Step 6: Commit**

```bash
git add src/github/ src/main.rs
git commit -m "feat: add GitHub GraphQL client for fetching issue trees"
```

---

### Task 6: TUI theme — stage symbols and colors

**Files:**
- Create: `src/tui/mod.rs`
- Create: `src/tui/theme.rs`
- Modify: `src/main.rs` (add `mod tui;`)

**Step 1: Define theme constants and stage rendering**

Create `src/tui/theme.rs`:

```rust
use ratatui::style::{Color, Style};
use ratatui::text::Span;

use crate::model::stage::StageStatus;

/// Stage indicator symbols
const STAGE_DONE: &str = "●";
const STAGE_WIP: &str = "◉";
const STAGE_NOT_STARTED: &str = "○";

/// Colors
const COLOR_DONE: Color = Color::Green;
const COLOR_WIP: Color = Color::Yellow;
const COLOR_NOT_STARTED: Color = Color::DarkGray;
const COLOR_ISSUE_OPEN: Color = Color::White;
const COLOR_ISSUE_CLOSED: Color = Color::DarkGray;
pub const COLOR_SELECTED: Color = Color::Rgb(50, 50, 80);

pub fn stage_span(status: StageStatus) -> Span<'static> {
    match status {
        StageStatus::Done => Span::styled(STAGE_DONE, Style::default().fg(COLOR_DONE)),
        StageStatus::InProgress => Span::styled(STAGE_WIP, Style::default().fg(COLOR_WIP)),
        StageStatus::NotStarted => {
            Span::styled(STAGE_NOT_STARTED, Style::default().fg(COLOR_NOT_STARTED))
        }
    }
}

pub fn issue_number_style(closed: bool) -> Style {
    if closed {
        Style::default().fg(COLOR_ISSUE_CLOSED)
    } else {
        Style::default().fg(COLOR_ISSUE_OPEN)
    }
}
```

Create `src/tui/mod.rs`:

```rust
pub mod theme;
```

Update `src/main.rs`:

```rust
mod github;
mod model;
mod tui;

fn main() {
    println!("tree-flow");
}
```

**Step 2: Write test for stage_span**

Add to `src/tui/theme.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_done_is_green_filled() {
        let span = stage_span(StageStatus::Done);
        assert_eq!(span.content.as_ref(), "●");
        assert_eq!(span.style.fg, Some(Color::Green));
    }

    #[test]
    fn stage_wip_is_yellow_ring() {
        let span = stage_span(StageStatus::InProgress);
        assert_eq!(span.content.as_ref(), "◉");
        assert_eq!(span.style.fg, Some(Color::Yellow));
    }

    #[test]
    fn stage_not_started_is_gray_empty() {
        let span = stage_span(StageStatus::NotStarted);
        assert_eq!(span.content.as_ref(), "○");
        assert_eq!(span.style.fg, Some(Color::DarkGray));
    }
}
```

**Step 3: Run tests**

Run: `cargo test -- tui::theme`
Expected: All 3 tests PASS

**Step 4: Commit**

```bash
git add src/tui/
git commit -m "feat: add TUI theme with stage indicator symbols and colors"
```

---

### Task 7: Tree widget — rendering IssueNode as tui-tree-widget items

**Files:**
- Create: `src/tui/tree_widget.rs`
- Modify: `src/tui/mod.rs`

**Step 1: Build function that converts IssueNode → TreeItem**

Create `src/tui/tree_widget.rs`:

```rust
use ratatui::text::{Line, Span};
use tui_tree_widget::TreeItem;

use crate::model::stage::StageKind;
use crate::model::tree::{IssueNode, IssueState};
use crate::tui::theme;

/// Convert an IssueNode tree into tui-tree-widget TreeItems.
/// Each node is identified by its issue number (as string).
pub fn build_tree_items(node: &IssueNode) -> TreeItem<'static, String> {
    let children: Vec<TreeItem<'static, String>> =
        node.children.iter().map(build_tree_items).collect();

    let line = build_issue_line(node);
    let id = node.number.to_string();

    if children.is_empty() {
        TreeItem::new_leaf(id, line)
    } else {
        TreeItem::new(id, line, children).expect("unique child ids")
    }
}

fn build_issue_line(node: &IssueNode) -> Line<'static> {
    let closed = node.state == IssueState::Closed;

    let mut spans: Vec<Span<'static>> = Vec::with_capacity(8);

    // Issue number
    spans.push(Span::styled(
        format!("#{}", node.number),
        theme::issue_number_style(closed),
    ));

    spans.push(Span::raw(" "));

    // Stage indicators
    for kind in StageKind::ALL {
        spans.push(theme::stage_span(node.stages.get(kind)));
    }

    Line::from(spans)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::stage::Stages;
    use crate::model::tree::IssueNode;

    fn make_node(number: u32, labels: &[&str], children: Vec<IssueNode>) -> IssueNode {
        IssueNode {
            number,
            title: format!("Issue #{}", number),
            state: IssueState::Open,
            url: format!("https://github.com/test/repo/issues/{}", number),
            stages: Stages::from_labels(
                &labels.iter().map(|l| l.to_string()).collect::<Vec<_>>(),
            ),
            children,
        }
    }

    #[test]
    fn single_node_renders() {
        let node = make_node(42, &["stage:spec:done", "stage:arch:wip"], vec![]);
        let item = build_tree_items(&node);
        // TreeItem created without panic — structure is valid
        assert_eq!(item.children().len(), 0);
    }

    #[test]
    fn tree_with_children() {
        let tree = make_node(
            1,
            &[],
            vec![
                make_node(2, &["stage:spec:done"], vec![]),
                make_node(3, &[], vec![make_node(4, &[], vec![])]),
            ],
        );
        let item = build_tree_items(&tree);
        assert_eq!(item.children().len(), 2);
    }
}
```

Update `src/tui/mod.rs`:

```rust
pub mod theme;
pub mod tree_widget;
```

**Step 2: Run tests**

Run: `cargo test -- tui::tree_widget`
Expected: All tests PASS

**Step 3: Commit**

```bash
git add src/tui/tree_widget.rs src/tui/mod.rs
git commit -m "feat: add tree widget converting IssueNode to TreeItems with stage indicators"
```

---

### Task 8: TUI app — event loop, navigation, browser open

**Files:**
- Create: `src/tui/app.rs`
- Modify: `src/tui/mod.rs`

**Step 1: Implement App struct and event loop**

Create `src/tui/app.rs`:

```rust
use std::io;

use anyhow::Result;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Layout},
    widgets::{Block, Borders},
    Terminal,
};
use tui_tree_widget::{Tree, TreeState};

use crate::model::tree::IssueNode;
use crate::tui::tree_widget::build_tree_items;
use crate::tui::theme;

pub struct App {
    root: IssueNode,
    tree_state: TreeState<String>,
    should_quit: bool,
}

impl App {
    pub fn new(root: IssueNode) -> Self {
        let mut tree_state = TreeState::default();
        // Open the root node by default
        tree_state.open(vec![root.number.to_string()]);
        Self {
            root,
            tree_state,
            should_quit: false,
        }
    }

    pub fn run(mut self) -> Result<()> {
        // Setup terminal
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen)?;
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;

        // Main loop
        while !self.should_quit {
            terminal.draw(|frame| self.draw(frame))?;
            self.handle_events()?;
        }

        // Cleanup
        disable_raw_mode()?;
        execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
        Ok(())
    }

    fn draw(&mut self, frame: &mut ratatui::Frame) {
        let area = frame.area();

        let items = vec![build_tree_items(&self.root)];

        let tree = Tree::new(&items)
            .expect("valid tree")
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(format!(" tree-flow: #{} ", self.root.number)),
            )
            .highlight_style(
                ratatui::style::Style::default().bg(theme::COLOR_SELECTED),
            );

        frame.render_stateful_widget(tree, area, &mut self.tree_state);
    }

    fn handle_events(&mut self) -> Result<()> {
        if event::poll(std::time::Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    return Ok(());
                }
                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
                    KeyCode::Down | KeyCode::Char('j') => self.tree_state.key_down(),
                    KeyCode::Up | KeyCode::Char('k') => self.tree_state.key_up(),
                    KeyCode::Left | KeyCode::Char('h') => self.tree_state.key_left(),
                    KeyCode::Right | KeyCode::Char('l') | KeyCode::Char(' ') => {
                        self.tree_state.toggle_selected();
                    }
                    KeyCode::Enter => self.open_selected_in_browser(),
                    KeyCode::Home => self.tree_state.select_first(),
                    KeyCode::End => self.tree_state.select_last(),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn open_selected_in_browser(&self) {
        let selected = self.tree_state.selected();
        if selected.is_empty() {
            return;
        }
        // Find the issue number from the selected path
        if let Some(number_str) = selected.last() {
            if let Some(node) = self.find_node_by_number(number_str) {
                let _ = open::that(&node.url);
            }
        }
    }

    fn find_node_by_number(&self, number_str: &str) -> Option<&IssueNode> {
        let number: u32 = number_str.parse().ok()?;
        find_in_tree(&self.root, number)
    }
}

fn find_in_tree(node: &IssueNode, number: u32) -> Option<&IssueNode> {
    if node.number == number {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_in_tree(child, number) {
            return Some(found);
        }
    }
    None
}
```

Update `src/tui/mod.rs`:

```rust
pub mod app;
pub mod theme;
pub mod tree_widget;
```

**Step 2: Verify compilation**

Run: `cargo build`
Expected: Compiles with no errors

**Step 3: Commit**

```bash
git add src/tui/app.rs src/tui/mod.rs
git commit -m "feat: add TUI app with event loop, navigation, and browser open"
```

---

### Task 9: CLI entry point — bring everything together

**Files:**
- Modify: `src/main.rs`

**Step 1: Wire up CLI parsing, GitHub client, and TUI**

Replace `src/main.rs`:

```rust
mod github;
mod model;
mod tui;

use anyhow::{bail, Context, Result};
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

    let client = GitHubClient::new(token);

    eprintln!("Fetching issue tree for {}...", issue_ref);

    let root = client
        .fetch_issue_tree(&issue_ref.owner, &issue_ref.repo, issue_ref.number)
        .await?;

    App::new(root).run()
}
```

**Step 2: Verify compilation**

Run: `cargo build`
Expected: Compiles successfully

**Step 3: Commit**

```bash
git add src/main.rs
git commit -m "feat: wire CLI, GitHub client, and TUI into main entry point"
```

---

### Task 10: Reload functionality

**Files:**
- Modify: `src/tui/app.rs`

**Step 1: Add reload support via channel**

The `r` key should reload data from GitHub. Since the TUI event loop is sync but fetching is async, we use a simple approach: store the client config and refetch in a blocking manner.

Update `src/tui/app.rs` — modify App to accept reload params:

```rust
use crate::github::GitHubClient;
use crate::model::IssueRef;

pub struct App {
    root: IssueNode,
    tree_state: TreeState<String>,
    should_quit: bool,
    issue_ref: IssueRef,
    token: String,
}

impl App {
    pub fn new(root: IssueNode, issue_ref: IssueRef, token: String) -> Self {
        let mut tree_state = TreeState::default();
        tree_state.open(vec![root.number.to_string()]);
        Self {
            root,
            tree_state,
            should_quit: false,
            issue_ref,
            token,
        }
    }
}
```

Add reload handler in `handle_events` for `KeyCode::Char('r')`:

```rust
KeyCode::Char('r') => {
    self.reload();
}
```

Add the reload method:

```rust
fn reload(&mut self) {
    let rt = tokio::runtime::Handle::current();
    let client = GitHubClient::new(self.token.clone());
    let issue_ref = self.issue_ref.clone();

    // Block on async fetch within the current tokio runtime
    match rt.block_on(client.fetch_issue_tree(
        &issue_ref.owner,
        &issue_ref.repo,
        issue_ref.number,
    )) {
        Ok(root) => {
            self.root = root;
            // Re-open root node
            self.tree_state = TreeState::default();
            self.tree_state.open(vec![self.root.number.to_string()]);
        }
        Err(_) => {
            // Silently fail — could add status bar later
        }
    }
}
```

Update `main.rs` to pass new params:

```rust
App::new(root, issue_ref, token).run()
```

**Step 2: Verify compilation**

Run: `cargo build`
Expected: Compiles

**Step 3: Commit**

```bash
git add src/tui/app.rs src/main.rs
git commit -m "feat: add reload (r key) to refresh issue tree from GitHub"
```

---

### Task 11: End-to-end manual test

**Files:** None (testing only)

**Step 1: Create test labels on a real GitHub repo**

You need a repo with sub-issues and stage labels. Create labels:
- `stage:spec:done`
- `stage:spec:wip`
- `stage:arch:done`
- `stage:arch:wip`
- `stage:plan:done`
- `stage:plan:wip`
- `stage:impl:done`
- `stage:impl:wip`
- `stage:review:done`
- `stage:review:wip`

**Step 2: Run the app**

```bash
export GITHUB_TOKEN=ghp_your_token
cargo run -- owner/repo#42
```

Expected: Interactive TUI showing the issue tree with colored stage indicators.

**Step 3: Test all keybindings**

- `j`/`k` — move up/down
- `Space`/`l` — expand/collapse
- `Enter` — opens browser
- `r` — reloads
- `q` — quits

**Step 4: Commit (if any fixes needed)**

```bash
git add -A
git commit -m "fix: adjustments from manual testing"
```

---

### Task 12: Bare number support (detect repo from git remote)

**Files:**
- Modify: `src/main.rs`

**Step 1: Add git remote detection**

Add to `src/main.rs` before IssueRef parsing:

```rust
use std::process::Command;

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
```

Update the issue parsing logic in `main()`:

```rust
let issue_ref: IssueRef = if let Ok(number) = cli.issue.parse::<u32>() {
    // Bare number — detect repo from git remote
    let (owner, repo) = detect_repo_from_git()
        .context("Cannot detect repository from git remote. Use owner/repo#N format.")?;
    IssueRef { owner, repo, number }
} else {
    cli.issue
        .parse()
        .map_err(|e: String| anyhow::anyhow!(e))?
};
```

**Step 2: Verify compilation**

Run: `cargo build`
Expected: Compiles

**Step 3: Test**

Run (inside a GitHub repo clone): `cargo run -- 42`
Expected: Detects owner/repo from git remote

**Step 4: Commit**

```bash
git add src/main.rs
git commit -m "feat: support bare issue number with git remote auto-detection"
```

---

## Summary

| Task | Component | Estimated complexity |
|------|-----------|---------------------|
| 1 | Project scaffold | Trivial |
| 2 | IssueRef parsing | Small |
| 3 | Stage model | Small |
| 4 | IssueNode tree | Small |
| 5 | GitHub GraphQL client | Medium |
| 6 | TUI theme | Small |
| 7 | Tree widget | Medium |
| 8 | TUI app event loop | Medium |
| 9 | CLI entry point | Small |
| 10 | Reload | Small |
| 11 | Manual e2e test | Small |
| 12 | Bare number support | Small |

Total: 12 tasks, linear dependencies (each builds on previous).
