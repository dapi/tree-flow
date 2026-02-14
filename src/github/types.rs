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
