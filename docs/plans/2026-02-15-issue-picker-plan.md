# Issue Picker Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** При запуске `tree-flow` без аргументов — показать список open issues текущего репозитория с fuzzy search, при выборе — перейти в дерево.

**Architecture:** Два режима в одном `App` через `enum AppMode { Picker, Tree }`. Picker загружает issues через REST API, фильтрует через `fuzzy-matcher`, при Enter загружает дерево выбранной issue. Esc из Tree возвращает в Picker.

**Tech Stack:** Rust, ratatui, crossterm, reqwest, fuzzy-matcher (новый crate), clap

**GitHub Issue:** #1

---

### Task 1: Добавить `fuzzy-matcher` dependency

**Files:**
- Modify: `Cargo.toml`

**Step 1: Добавить зависимость**

В `Cargo.toml` в секцию `[dependencies]` добавить:

```toml
fuzzy-matcher = "0.3"
```

**Step 2: Проверить компиляцию**

Run: `cargo check`
Expected: компиляция без ошибок

**Step 3: Commit**

```bash
git add Cargo.toml Cargo.lock
git commit -m "chore: add fuzzy-matcher dependency"
```

---

### Task 2: Добавить тип `IssueSummary`

**Files:**
- Modify: `src/model/tree.rs`
- Modify: `src/model/mod.rs`

**Step 1: Написать тест**

В `src/model/tree.rs` добавить в блок `#[cfg(test)] mod tests` тест:

```rust
#[test]
fn issue_summary_search_string() {
    let summary = IssueSummary {
        number: 42,
        title: "Add fuzzy search".to_string(),
    };
    assert_eq!(summary.search_string(), "42 Add fuzzy search");
}
```

**Step 2: Запустить тест, убедиться что FAIL**

Run: `cargo test issue_summary_search_string`
Expected: FAIL — `IssueSummary` не определён

**Step 3: Реализовать `IssueSummary`**

В `src/model/tree.rs` добавить перед `IssueNode`:

```rust
#[derive(Debug, Clone)]
pub struct IssueSummary {
    pub number: u32,
    pub title: String,
}

impl IssueSummary {
    pub fn search_string(&self) -> String {
        format!("{} {}", self.number, self.title)
    }
}
```

В `src/model/mod.rs` добавить re-export:

```rust
pub use tree::IssueSummary;
```

**Step 4: Запустить тест, убедиться что PASS**

Run: `cargo test issue_summary_search_string`
Expected: PASS

**Step 5: Commit**

```bash
git add src/model/tree.rs src/model/mod.rs
git commit -m "feat: add IssueSummary type with search_string()"
```

---

### Task 3: Добавить `fetch_issues` в `GitHubClient`

**Files:**
- Modify: `src/github/client.rs`

Этот метод использует REST API (не GraphQL), потому что для плоского списка issues REST проще и не требует строить вручную вложенный query.

**Step 1: Написать тест десериализации**

В `src/github/client.rs` добавить в блок `#[cfg(test)] mod tests`:

```rust
#[test]
fn parse_rest_issues_response() {
    let json = r#"[
        {"number": 42, "title": "First issue", "state": "open"},
        {"number": 7, "title": "Second issue", "state": "open"}
    ]"#;
    let items: Vec<RestIssue> = serde_json::from_str(json).unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].number, 42);
    assert_eq!(items[0].title, "First issue");
}
```

**Step 2: Запустить тест, убедиться что FAIL**

Run: `cargo test parse_rest_issues_response`
Expected: FAIL — `RestIssue` не определён

**Step 3: Реализовать**

В `src/github/client.rs` добавить структуру и метод:

```rust
use crate::model::IssueSummary;

#[derive(Debug, Deserialize)]
struct RestIssue {
    number: u32,
    title: String,
    #[allow(dead_code)]
    state: String,
    pull_request: Option<serde_json::Value>,
}
```

Добавить `use serde::Deserialize;` в imports файла.

В `impl GitHubClient` добавить метод:

```rust
pub async fn fetch_issues(&self, owner: &str, repo: &str) -> Result<Vec<IssueSummary>> {
    let url = format!(
        "https://api.github.com/repos/{}/{}/issues?state=open&per_page=100&sort=updated",
        owner, repo
    );

    let response = self
        .client
        .get(&url)
        .bearer_auth(&self.token)
        .header("User-Agent", "tree-flow")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .context("Failed to fetch issues from GitHub API")?;

    let status = response.status();
    if !status.is_success() {
        let text = response.text().await.unwrap_or_default();
        bail!("GitHub API returned {}: {}", status, text);
    }

    let rest_issues: Vec<RestIssue> = response
        .json()
        .await
        .context("Failed to parse issues response")?;

    // GitHub REST /issues endpoint also returns PRs; filter them out
    let issues = rest_issues
        .into_iter()
        .filter(|i| i.pull_request.is_none())
        .map(|i| IssueSummary {
            number: i.number,
            title: i.title,
        })
        .collect();

    Ok(issues)
}
```

**Step 4: Запустить тест, убедиться что PASS**

Run: `cargo test parse_rest_issues_response`
Expected: PASS

**Step 5: Commit**

```bash
git add src/github/client.rs
git commit -m "feat: add fetch_issues() REST API method"
```

---

### Task 4: Сделать CLI аргумент опциональным

**Files:**
- Modify: `src/main.rs`

**Step 1: Изменить `Cli` struct**

В `src/main.rs` заменить `issue: String` на:

```rust
#[derive(Parser)]
#[command(name = "tree-flow", about = "TUI for GitHub issue trees with stage tracking")]
struct Cli {
    /// Issue reference: owner/repo#42, GitHub URL, or bare number. Omit to browse issues.
    issue: Option<String>,
}
```

**Step 2: Разделить логику в `main()`**

Заменить текущую `main()` на:

```rust
#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    let token = resolve_token()
        .context("GitHub token not found. Either:\n  export GITHUB_TOKEN=ghp_your_token\n  or: gh auth login")?;

    let client = GitHubClient::new(token.clone());

    match cli.issue {
        Some(issue_arg) => {
            let issue_ref: IssueRef = if let Ok(number) = issue_arg.parse::<u32>() {
                let (owner, repo) = detect_repo_from_git()
                    .context("Cannot detect repository from git remote. Use owner/repo#N format.")?;
                IssueRef { owner, repo, number }
            } else {
                issue_arg
                    .parse()
                    .map_err(|e: String| anyhow::anyhow!(e))?
            };

            eprintln!("Fetching issue tree for {}...", issue_ref);
            let root = client
                .fetch_issue_tree(&issue_ref.owner, &issue_ref.repo, issue_ref.number)
                .await?;

            App::run_tree(root, issue_ref, token)
        }
        None => {
            let (owner, repo) = detect_repo_from_git()
                .context("Cannot detect repository from git remote. Run from a git repo with GitHub origin.")?;

            eprintln!("Fetching issues for {}/{}...", owner, repo);
            let issues = client.fetch_issues(&owner, &repo).await?;

            App::run_picker(issues, owner, repo, token)
        }
    }
}
```

Примечание: `App::run_tree` и `App::run_picker` — новые entry points, которые будут созданы в следующей задаче. На этом шаге код не скомпилируется — это ожидаемо, компиляция проверяется после Task 5.

**Step 3: Commit (WIP)**

```bash
git add src/main.rs
git commit -m "feat: make CLI issue argument optional"
```

---

### Task 5: Рефакторинг App — добавить AppMode и два entry point

**Files:**
- Modify: `src/tui/app.rs`

Это самая большая задача. App получает два режима и два конструктора.

**Step 1: Заменить поля App на AppMode**

Заменить содержимое `src/tui/app.rs`:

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
    widgets::{Block, Borders},
    Terminal,
};
use tui_tree_widget::{Tree, TreeState};

use crate::github::GitHubClient;
use crate::model::tree::{IssueSummary, IssueNode};
use crate::model::IssueRef;
use crate::tui::theme;
use crate::tui::tree_widget::build_tree_items;

enum AppMode {
    Picker,
    Tree,
}

pub struct App {
    mode: AppMode,
    // Shared
    owner: String,
    repo: String,
    token: String,
    should_quit: bool,
    // Picker state
    issues: Vec<IssueSummary>,
    filter: String,
    filtered_indices: Vec<usize>,
    picker_selected: usize,
    // Tree state
    root: Option<IssueNode>,
    tree_state: TreeState<String>,
    issue_ref: Option<IssueRef>,
}

impl App {
    pub fn run_picker(issues: Vec<IssueSummary>, owner: String, repo: String, token: String) -> Result<()> {
        let issue_count = issues.len();
        let filtered_indices: Vec<usize> = (0..issue_count).collect();
        let mut app = Self {
            mode: AppMode::Picker,
            owner,
            repo,
            token,
            should_quit: false,
            issues,
            filter: String::new(),
            filtered_indices,
            picker_selected: 0,
            root: None,
            tree_state: TreeState::default(),
            issue_ref: None,
        };
        app.run_loop()
    }

    pub fn run_tree(root: IssueNode, issue_ref: IssueRef, token: String) -> Result<()> {
        let mut tree_state = TreeState::default();
        tree_state.open(vec![root.number.to_string()]);
        let mut app = Self {
            mode: AppMode::Tree,
            owner: issue_ref.owner.clone(),
            repo: issue_ref.repo.clone(),
            token,
            should_quit: false,
            issues: vec![],
            filter: String::new(),
            filtered_indices: vec![],
            picker_selected: 0,
            root: Some(root),
            tree_state,
            issue_ref: Some(issue_ref),
        };
        app.run_loop()
    }

    fn run_loop(&mut self) -> Result<()> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen)?;
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;

        while !self.should_quit {
            terminal.draw(|frame| self.draw(frame))?;
            self.handle_events()?;
        }

        disable_raw_mode()?;
        execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
        Ok(())
    }

    fn draw(&mut self, frame: &mut ratatui::Frame) {
        match self.mode {
            AppMode::Picker => self.draw_picker(frame),
            AppMode::Tree => self.draw_tree(frame),
        }
    }

    fn handle_events(&mut self) -> Result<()> {
        if event::poll(std::time::Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    return Ok(());
                }
                match self.mode {
                    AppMode::Picker => self.handle_picker_key(key.code),
                    AppMode::Tree => self.handle_tree_key(key.code),
                }
            }
        }
        Ok(())
    }

    // ── Tree mode (existing logic) ──

    fn draw_tree(&mut self, frame: &mut ratatui::Frame) {
        let area = frame.area();
        let root = match &self.root {
            Some(r) => r,
            None => return,
        };

        let items = vec![build_tree_items(root)];
        let tree = Tree::new(&items)
            .expect("valid tree")
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(format!(" tree-flow: #{} ", root.number)),
            )
            .highlight_style(
                ratatui::style::Style::default().bg(theme::COLOR_SELECTED),
            );

        frame.render_stateful_widget(tree, area, &mut self.tree_state);
    }

    fn handle_tree_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Esc => {
                // If started with issue arg (no issues list), quit. Otherwise go back to picker.
                if self.issues.is_empty() {
                    self.should_quit = true;
                } else {
                    self.mode = AppMode::Picker;
                }
            }
            KeyCode::Down | KeyCode::Char('j') => { self.tree_state.key_down(); }
            KeyCode::Up | KeyCode::Char('k') => { self.tree_state.key_up(); }
            KeyCode::Left | KeyCode::Char('h') => { self.tree_state.key_left(); }
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Char(' ') => {
                self.tree_state.toggle_selected();
            }
            KeyCode::Char('r') => self.reload_tree(),
            KeyCode::Enter => self.open_selected_in_browser(),
            KeyCode::Home => { self.tree_state.select_first(); }
            KeyCode::End => { self.tree_state.select_last(); }
            _ => {}
        }
    }

    fn reload_tree(&mut self) {
        let issue_ref = match &self.issue_ref {
            Some(r) => r.clone(),
            None => return,
        };
        let rt = tokio::runtime::Handle::current();
        let client = GitHubClient::new(self.token.clone());

        match rt.block_on(client.fetch_issue_tree(
            &issue_ref.owner,
            &issue_ref.repo,
            issue_ref.number,
        )) {
            Ok(root) => {
                self.tree_state = TreeState::default();
                self.tree_state.open(vec![root.number.to_string()]);
                self.root = Some(root);
            }
            Err(_) => {}
        }
    }

    fn open_selected_in_browser(&self) {
        let selected = self.tree_state.selected();
        if selected.is_empty() {
            return;
        }
        if let Some(number_str) = selected.last() {
            if let Some(node) = self.find_node_by_number(number_str) {
                let _ = open::that(&node.url);
            }
        }
    }

    fn find_node_by_number(&self, number_str: &str) -> Option<&IssueNode> {
        let number: u32 = number_str.parse().ok()?;
        let root = self.root.as_ref()?;
        find_in_tree(root, number)
    }

    // ── Picker mode (new) — placeholder, implemented in next tasks ──

    fn draw_picker(&self, _frame: &mut ratatui::Frame) {
        // TODO: Task 6
    }

    fn handle_picker_key(&mut self, _code: KeyCode) {
        // TODO: Task 7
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

**Step 2: Проверить компиляцию**

Run: `cargo check`
Expected: компиляция без ошибок (picker методы — заглушки)

**Step 3: Проверить что существующие тесты проходят**

Run: `cargo test`
Expected: все 20 существующих тестов PASS

**Step 4: Commit**

```bash
git add src/tui/app.rs src/main.rs
git commit -m "refactor: split App into Picker and Tree modes"
```

---

### Task 6: Реализовать рендеринг Picker

**Files:**
- Modify: `src/tui/app.rs`

**Step 1: Реализовать `draw_picker`**

Заменить заглушку `draw_picker` в `src/tui/app.rs`:

```rust
fn draw_picker(&self, frame: &mut ratatui::Frame) {
    use ratatui::layout::{Constraint, Layout};
    use ratatui::style::{Color, Style};
    use ratatui::text::{Line, Span};
    use ratatui::widgets::{List, ListItem, ListState, Paragraph};

    let area = frame.area();
    let total = self.issues.len();
    let shown = self.filtered_indices.len();

    let chunks = Layout::vertical([
        Constraint::Length(3), // header + filter
        Constraint::Min(1),   // list
    ])
    .split(area);

    // Header with filter input
    let filter_text = if self.filter.is_empty() {
        format!(" tree-flow: {}/{} ({} issues) > ", self.owner, self.repo, total)
    } else {
        format!(
            " tree-flow: {}/{} ({}/{}) > {}",
            self.owner, self.repo, shown, total, self.filter
        )
    };
    let header = Paragraph::new(filter_text)
        .block(Block::default().borders(Borders::BOTTOM));
    frame.render_widget(header, chunks[0]);

    // Issue list
    let items: Vec<ListItem> = self
        .filtered_indices
        .iter()
        .map(|&idx| {
            let issue = &self.issues[idx];
            let line = Line::from(vec![
                Span::styled(
                    format!("#{:<6}", issue.number),
                    Style::default().fg(Color::Cyan),
                ),
                Span::raw(&issue.title),
            ]);
            ListItem::new(line)
        })
        .collect();

    let mut list_state = ListState::default();
    if !items.is_empty() {
        list_state.select(Some(self.picker_selected));
    }

    let list = List::new(items)
        .highlight_style(Style::default().bg(theme::COLOR_SELECTED))
        .highlight_symbol("→ ");

    frame.render_stateful_widget(list, chunks[1], &mut list_state);
}
```

**Step 2: Проверить компиляцию**

Run: `cargo check`
Expected: компиляция без ошибок

**Step 3: Commit**

```bash
git add src/tui/app.rs
git commit -m "feat: implement picker screen rendering"
```

---

### Task 7: Реализовать fuzzy search и фильтрацию

**Files:**
- Modify: `src/tui/app.rs`

**Step 1: Добавить метод `update_filter`**

В `impl App` добавить:

```rust
fn update_filter(&mut self) {
    if self.filter.is_empty() {
        self.filtered_indices = (0..self.issues.len()).collect();
    } else {
        use fuzzy_matcher::skim::SkimMatcherV2;
        use fuzzy_matcher::FuzzyMatcher;

        let matcher = SkimMatcherV2::default();
        let mut scored: Vec<(usize, i64)> = self
            .issues
            .iter()
            .enumerate()
            .filter_map(|(idx, issue)| {
                matcher
                    .fuzzy_match(&issue.search_string(), &self.filter)
                    .map(|score| (idx, score))
            })
            .collect();

        scored.sort_by(|a, b| b.1.cmp(&a.1));
        self.filtered_indices = scored.into_iter().map(|(idx, _)| idx).collect();
    }

    // Reset selection when filter changes
    self.picker_selected = 0;
}
```

**Step 2: Реализовать `handle_picker_key`**

Заменить заглушку `handle_picker_key`:

```rust
fn handle_picker_key(&mut self, code: KeyCode) {
    match code {
        KeyCode::Esc => {
            if !self.filter.is_empty() {
                self.filter.clear();
                self.update_filter();
            } else {
                self.should_quit = true;
            }
        }
        KeyCode::Char('q') if self.filter.is_empty() => {
            self.should_quit = true;
        }
        KeyCode::Down | KeyCode::Char('j') if self.filter.is_empty() => {
            if !self.filtered_indices.is_empty() {
                self.picker_selected = (self.picker_selected + 1) % self.filtered_indices.len();
            }
        }
        KeyCode::Up | KeyCode::Char('k') if self.filter.is_empty() => {
            if !self.filtered_indices.is_empty() {
                self.picker_selected = self
                    .picker_selected
                    .checked_sub(1)
                    .unwrap_or(self.filtered_indices.len() - 1);
            }
        }
        KeyCode::Down => {
            if !self.filtered_indices.is_empty() {
                self.picker_selected = (self.picker_selected + 1) % self.filtered_indices.len();
            }
        }
        KeyCode::Up => {
            if !self.filtered_indices.is_empty() {
                self.picker_selected = self
                    .picker_selected
                    .checked_sub(1)
                    .unwrap_or(self.filtered_indices.len() - 1);
            }
        }
        KeyCode::Enter => self.select_issue(),
        KeyCode::Backspace => {
            self.filter.pop();
            self.update_filter();
        }
        KeyCode::Char(c) => {
            self.filter.push(c);
            self.update_filter();
        }
        _ => {}
    }
}
```

Логика j/k: когда фильтр пустой, j/k навигируют. Когда фильтр набирается — j/k вводятся как символы (потому что `Char('j')` перехватится раньше, если `filter.is_empty()`). Стрелки вверх/вниз всегда навигируют.

**Step 3: Добавить `select_issue`**

```rust
fn select_issue(&mut self) {
    if self.filtered_indices.is_empty() {
        return;
    }
    let idx = self.filtered_indices[self.picker_selected];
    let issue = &self.issues[idx];
    let issue_ref = IssueRef {
        owner: self.owner.clone(),
        repo: self.repo.clone(),
        number: issue.number,
    };

    let rt = tokio::runtime::Handle::current();
    let client = GitHubClient::new(self.token.clone());

    match rt.block_on(client.fetch_issue_tree(&issue_ref.owner, &issue_ref.repo, issue_ref.number))
    {
        Ok(root) => {
            self.tree_state = TreeState::default();
            self.tree_state.open(vec![root.number.to_string()]);
            self.root = Some(root);
            self.issue_ref = Some(issue_ref);
            self.mode = AppMode::Tree;
        }
        Err(_) => {
            // TODO: show error in status bar
        }
    }
}
```

**Step 4: Проверить компиляцию**

Run: `cargo check`
Expected: компиляция без ошибок

**Step 5: Проверить все тесты**

Run: `cargo test`
Expected: все тесты PASS

**Step 6: Commit**

```bash
git add src/tui/app.rs
git commit -m "feat: implement fuzzy search and picker keybindings"
```

---

### Task 8: Проверить clippy и форматирование

**Files:** все изменённые

**Step 1: Проверить clippy**

Run: `cargo clippy`
Expected: без предупреждений. Если есть — исправить.

**Step 2: Проверить форматирование**

Run: `cargo fmt --check`
Expected: без ошибок. Если есть:

Run: `cargo fmt`

**Step 3: Запустить все тесты**

Run: `cargo test`
Expected: все тесты PASS

**Step 4: Commit (если были исправления)**

```bash
git add -A
git commit -m "chore: fix clippy warnings and formatting"
```

---

### Task 9: Ручное тестирование

**Тест 1: Запуск с аргументом (регрессия)**

```bash
GITHUB_TOKEN=... cargo run -- owner/repo#42
```

Expected: работает как раньше — показывает дерево.

**Тест 2: Запуск без аргументов**

```bash
cd /path/to/repo-with-github-remote
GITHUB_TOKEN=... cargo run
```

Expected: показывает список issues с fuzzy search. Набор текста фильтрует. Enter открывает дерево. Esc из дерева возвращает в список. q закрывает.

**Тест 3: Запуск без git remote**

```bash
cd /tmp && GITHUB_TOKEN=... cargo run
```

Expected: ошибка "Cannot detect repository from git remote."
