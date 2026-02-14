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
        1 + self.children.iter().map(|c| c.total_count()).sum::<usize>()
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
        assert_eq!(flat[0].0, 0);
        assert_eq!(flat[0].1.number, 1);
    }

    #[test]
    fn flatten_tree() {
        let tree = IssueNode {
            children: vec![
                leaf(2),
                IssueNode {
                    children: vec![leaf(4)],
                    ..leaf(3)
                },
            ],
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
