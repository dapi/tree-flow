# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

tree-flow — TUI-приложение на Rust для визуализации деревьев GitHub issues со стадийным трекингом. Отображает иерархию sub-issues с индикаторами прогресса по 5 стадиям разработки (spec, arch, plan, impl, review). Только чтение (read-only).

## Commands

```bash
cargo build                          # Debug-сборка
cargo build --release                # Релизная сборка
cargo test                           # Все тесты (20 тестов)
cargo test model::issue_ref          # Тесты одного модуля
cargo test parse_owner_repo_hash     # Один тест по имени
cargo test -- --nocapture            # С выводом println!
cargo clippy                         # Линтер
cargo fmt --check                    # Проверка форматирования
cargo fmt                            # Автоформатирование
```

Для запуска нужен `GITHUB_TOKEN`:
```bash
cargo run -- owner/repo#42                              # compact формат
cargo run -- https://github.com/owner/repo/issues/42    # URL формат
cargo run -- 42                                         # bare номер (auto-detect repo из git remote)
```

## Architecture

```
src/
├── main.rs              # CLI (clap) → GitHubClient → App event loop
├── github/
│   ├── client.rs        # GraphQL клиент (reqwest + tokio), IssueData → IssueNode конвертация
│   ├── query.rs         # Построение GraphQL запроса (4 уровня вложенности, GraphQL не поддерживает рекурсию)
│   └── types.rs         # Serde-типы для GraphQL ответа
├── model/
│   ├── issue_ref.rs     # IssueRef: парсинг 3 форматов (owner/repo#N, URL, bare number), FromStr + Display
│   ├── stage.rs         # StageKind(5 стадий) × StageStatus(3 статуса), резолвинг из GitHub labels (stage:kind:status)
│   └── tree.rs          # IssueNode — рекурсивное дерево с children, stages, state
└── tui/
    ├── app.rs           # Event loop (crossterm), state management, keybindings (j/k/h/l/space/enter/r/q)
    ├── theme.rs         # Цвета и символы: ● (done/green), ◉ (wip/yellow), ○ (not started/gray)
    └── tree_widget.rs   # IssueNode → TreeItem конвертация для tui-tree-widget
```

**Поток данных:** CLI args → IssueRef parsing → GitHub GraphQL (bearer auth) → IssueData → IssueNode tree → ratatui TreeWidget rendering

## Key Design Decisions

- **Stage tracking через GitHub labels** формата `stage:{kind}:{status}` (done перекрывает wip при наличии обоих)
- **GraphQL с 4-уровневой вложенностью** — GitHub GraphQL не поддерживает рекурсию, поэтому запрос строится вручную
- **Блокирующий reload** через `tokio::runtime::Handle::current().block_on()` внутри sync event loop
- **anyhow** для error handling во всём проекте

## Testing Patterns

Тесты расположены внутри модулей (`#[cfg(test)] mod tests`). Основные группы:
- `model::issue_ref::tests` — парсинг всех форматов IssueRef
- `model::stage::tests` — резолвинг labels → stages, приоритет done над wip
- `model::tree::tests` — flatten дерева (DFS)
- `github::client::tests` — конвертация IssueData → IssueNode
- `tui::theme::tests` и `tui::tree_widget::tests` — рендеринг
