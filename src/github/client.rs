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
                nodes: labels
                    .into_iter()
                    .map(|l| LabelNode {
                        name: l.to_string(),
                    })
                    .collect(),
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
