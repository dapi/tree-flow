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
