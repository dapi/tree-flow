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
