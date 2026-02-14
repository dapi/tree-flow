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
use crate::model::tree::IssueNode;
use crate::model::IssueRef;
use crate::tui::theme;
use crate::tui::tree_widget::build_tree_items;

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

    pub fn run(mut self) -> Result<()> {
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
                    KeyCode::Down | KeyCode::Char('j') => {
                        self.tree_state.key_down();
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        self.tree_state.key_up();
                    }
                    KeyCode::Left | KeyCode::Char('h') => {
                        self.tree_state.key_left();
                    }
                    KeyCode::Right | KeyCode::Char('l') | KeyCode::Char(' ') => {
                        self.tree_state.toggle_selected();
                    }
                    KeyCode::Char('r') => {
                        self.reload();
                    }
                    KeyCode::Enter => self.open_selected_in_browser(),
                    KeyCode::Home => {
                        self.tree_state.select_first();
                    }
                    KeyCode::End => {
                        self.tree_state.select_last();
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn reload(&mut self) {
        let rt = tokio::runtime::Handle::current();
        let client = GitHubClient::new(self.token.clone());
        let issue_ref = self.issue_ref.clone();

        match rt.block_on(client.fetch_issue_tree(
            &issue_ref.owner,
            &issue_ref.repo,
            issue_ref.number,
        )) {
            Ok(root) => {
                self.root = root;
                self.tree_state = TreeState::default();
                self.tree_state.open(vec![self.root.number.to_string()]);
            }
            Err(_) => {
                // Silently fail — could add status bar later
            }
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
