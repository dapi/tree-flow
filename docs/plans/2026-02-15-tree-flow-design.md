# tree-flow Design Document

## Overview

Terminal utility (Linux/macOS) for visualizing GitHub issue trees with stage tracking.
Displays hierarchical sub-issues as an interactive TUI tree, with each issue showing
its progress through 5 development stages.

## Core Decisions

| Parameter       | Choice                                        |
|-----------------|-----------------------------------------------|
| Language        | Rust                                          |
| TUI framework   | ratatui + crossterm                           |
| Dependencies    | GitHub sub-issues API (GraphQL)               |
| Mode            | Interactive TUI                               |
| Stage tracking  | Labels on issues (`stage:X:wip`, `stage:X:done`) |
| Actions         | Read-only (view only, no mutations)           |
| Auth            | `GITHUB_TOKEN` environment variable           |

## Stages

Five development stages, tracked via GitHub labels:

| Stage   | WIP label          | Done label          | Description          |
|---------|--------------------|--------------------|----------------------|
| Spec    | `stage:spec:wip`   | `stage:spec:done`  | Requirements/spec    |
| Arch    | `stage:arch:wip`   | `stage:arch:done`  | Architecture design  |
| Plan    | `stage:plan:wip`   | `stage:plan:done`  | Implementation plan  |
| Impl    | `stage:impl:wip`   | `stage:impl:done`  | Implementation       |
| Review  | `stage:review:wip` | `stage:review:done`| PR review cycle      |

## Visual Representation

```
#42 ●●◉○○
├── #43 ●●●●●
├── #44 ●◉○○○
│   ├── #46 ●○○○○
│   └── #47 ○○○○○
└── #45 ●●●●◉
```

### Stage indicators

- `●` (green) — stage completed (`stage:X:done` label present)
- `◉` (yellow) — stage in progress (`stage:X:wip` label present)
- `○` (dark gray) — stage not started (no label)

### Node display

- Issue number only (`#42`), no title in the tree
- Issue number is an OSC 8 terminal hyperlink (clickable in supporting terminals)
- Closed issues displayed in dim/strikethrough style

## Interactivity

| Key         | Action                                     |
|-------------|--------------------------------------------|
| `↑`/`↓`, `j`/`k` | Navigate tree                       |
| `Enter`     | Open issue in browser (`xdg-open`/`open`)  |
| `Space`     | Collapse/expand subtree                    |
| `r`         | Reload data from GitHub                    |
| `q`/`Esc`   | Quit                                       |

Cursor highlights the current node (full row highlight).

## Architecture

```
┌─────────────┐    ┌───────────────┐    ┌──────────┐
│  CLI args   │───▶│ GitHub client │───▶│ TUI app  │
│  (clap)     │    │ (reqwest +    │    │ (ratatui │
│             │    │  GraphQL)     │    │ + cross-  │
│             │    │               │    │  term)    │
└─────────────┘    └───────────────┘    └──────────┘
```

### Crates

| Crate       | Purpose                    |
|-------------|----------------------------|
| `clap`      | CLI argument parsing       |
| `reqwest`   | HTTP client for GitHub API |
| `serde`     | JSON deserialization       |
| `ratatui`   | TUI framework              |
| `crossterm` | Terminal backend           |
| `tokio`     | Async runtime              |
| `open`      | Open URLs in browser       |

### Modules

```
src/
├── main.rs          # Entry point, CLI parsing, app setup
├── github/
│   ├── mod.rs
│   ├── client.rs    # GitHub GraphQL client
│   ├── types.rs     # Issue, Label, SubIssue types
│   └── query.rs     # GraphQL query construction
├── model/
│   ├── mod.rs
│   ├── tree.rs      # IssueTree data structure
│   └── stage.rs     # Stage enum and state resolution
└── tui/
    ├── mod.rs
    ├── app.rs        # App state, event loop
    ├── tree_widget.rs # Custom ratatui tree widget
    └── theme.rs      # Colors and symbols
```

## Data Fetching

### GraphQL Query

Uses GitHub GraphQL API with `GraphQL-Features: sub_issues` header.

```graphql
query($owner: String!, $repo: String!, $number: Int!) {
  repository(owner: $owner, name: $repo) {
    issue(number: $number) {
      number
      title
      state
      url
      labels(first: 20) { nodes { name } }
      subIssues(first: 50) {
        nodes {
          number
          title
          state
          url
          labels(first: 20) { nodes { name } }
          subIssues(first: 50) {
            nodes {
              number
              title
              state
              url
              labels(first: 20) { nodes { name } }
              subIssues(first: 50) {
                nodes {
                  number title state url
                  labels(first: 20) { nodes { name } }
                }
              }
            }
          }
        }
      }
    }
  }
}
```

**Depth limitation:** GraphQL does not support recursion. Fixed at 4 levels of nesting
in a single query. For deeper trees — lazy loading on expand (future enhancement).

### Authentication

Token from `GITHUB_TOKEN` environment variable. Clear error message if not set.

## CLI Interface

```bash
# Full reference
tree-flow owner/repo#42

# GitHub URL
tree-flow https://github.com/owner/repo/issues/42

# From current git repo (detects owner/repo from git remote)
tree-flow 42
```

## Non-Goals (explicitly out of scope)

- Writing to GitHub (no label changes, no issue creation)
- GitHub Projects integration
- Task lists parsing (only sub-issues API)
- Caching / offline mode
- Configuration file
