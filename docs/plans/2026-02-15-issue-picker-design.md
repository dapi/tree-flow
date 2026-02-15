# Issue Picker: запуск без аргументов

## Summary

При запуске `tree-flow` без аргументов приложение определяет репозиторий из git remote, загружает список открытых issues и показывает их в интерактивном списке с fuzzy search. При выборе issue — переходит в текущий режим дерева. Esc из дерева возвращает в список.

## Подход

Два режима в одном `App` через `enum AppMode { Picker, Tree }`. Минимальные изменения архитектуры, один event loop, общий state.

## CLI

- `Cli.issue` становится `Option<String>`
- Если аргумент есть — текущее поведение (сразу дерево)
- Если нет — detect repo из git remote → fetch issues → Picker mode

## Новые типы

```rust
struct IssueSummary {
    number: u32,
    title: String,
    state: IssueState,
    labels: Vec<String>,
}
```

## GitHubClient: fetch_issues

REST API: `GET /repos/{owner}/{repo}/issues?state=open&per_page=100&sort=updated`

Возвращает `Vec<IssueSummary>`. MVP — первые 100 issues без пагинации.

## App modes

```rust
enum AppMode {
    Picker {
        issues: Vec<IssueSummary>,
        filter: String,
        selected: usize,
        filtered_indices: Vec<usize>,
    },
    Tree {
        root: IssueNode,
        tree_state: TreeState<String>,
        issue_ref: IssueRef,
    },
}
```

## Keybindings

### Picker mode
- Буквы/цифры — ввод в фильтр
- Backspace — стереть символ
- j/k или стрелки — вверх/вниз по списку
- Enter — выбрать issue, загрузить дерево, перейти в Tree mode
- q — выход
- Esc — очистить фильтр (если есть), иначе выход

### Tree mode
- Все текущие keybindings
- Esc — возврат в Picker (вместо выхода)
- q — выход из приложения

## Fuzzy search

Crate: `fuzzy-matcher` (SkimMatcherV2). Фильтрация по `"{number} {title}"`. Сортировка по score. Подсветка совпадений.

## Рендеринг Picker

```
 tree-flow: owner/repo (42 issues)
 > filter_text_here
 ──────────────────────
   #123 Some issue title
 → #42  Another issue with matching text
   #7   Third issue
```

- Поле фильтра сверху
- Список issues с номером и заголовком
- Текущая позиция выделена (→ или highlight)
- Совпадения fuzzy search подсвечены

## Что НЕ входит в scope

- Пагинация (>100 issues)
- Фильтрация по labels/state из UI
- Показ sub-issues count в списке
- Кеширование списка issues
