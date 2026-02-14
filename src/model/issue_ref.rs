use std::str::FromStr;

#[derive(Debug, Clone, PartialEq)]
pub struct IssueRef {
    pub owner: String,
    pub repo: String,
    pub number: u32,
}

impl IssueRef {
    pub fn url(&self) -> String {
        format!(
            "https://github.com/{}/{}/issues/{}",
            self.owner, self.repo, self.number
        )
    }
}

impl FromStr for IssueRef {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        // Try GitHub URL format: https://github.com/owner/repo/issues/42
        if let Some(path) = s
            .strip_prefix("https://github.com/")
            .or_else(|| s.strip_prefix("http://github.com/"))
        {
            let parts: Vec<&str> = path.split('/').collect();
            if parts.len() >= 4 && parts[2] == "issues" {
                let number = parts[3]
                    .parse::<u32>()
                    .map_err(|_| format!("Invalid issue number: {}", parts[3]))?;
                return Ok(IssueRef {
                    owner: parts[0].to_string(),
                    repo: parts[1].to_string(),
                    number,
                });
            }
            return Err(format!("Invalid GitHub URL: {}", s));
        }

        // Try owner/repo#number format
        if let Some((repo_part, num_str)) = s.split_once('#') {
            let number = num_str
                .parse::<u32>()
                .map_err(|_| format!("Invalid issue number: {}", num_str))?;
            if let Some((owner, repo)) = repo_part.split_once('/') {
                if !owner.is_empty() && !repo.is_empty() {
                    return Ok(IssueRef {
                        owner: owner.to_string(),
                        repo: repo.to_string(),
                        number,
                    });
                }
            }
        }

        Err(format!(
            "Invalid issue reference: '{}'. Expected: owner/repo#42 or GitHub URL",
            s
        ))
    }
}

impl std::fmt::Display for IssueRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}#{}", self.owner, self.repo, self.number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_owner_repo_hash_number() {
        let r: IssueRef = "octocat/hello-world#42".parse().unwrap();
        assert_eq!(r.owner, "octocat");
        assert_eq!(r.repo, "hello-world");
        assert_eq!(r.number, 42);
    }

    #[test]
    fn parse_github_url() {
        let r: IssueRef = "https://github.com/octocat/hello-world/issues/42"
            .parse()
            .unwrap();
        assert_eq!(r.owner, "octocat");
        assert_eq!(r.repo, "hello-world");
        assert_eq!(r.number, 42);
    }

    #[test]
    fn parse_bare_number_fails() {
        assert!("42".parse::<IssueRef>().is_err());
    }

    #[test]
    fn parse_invalid_format() {
        assert!("not-valid".parse::<IssueRef>().is_err());
        assert!("owner/repo".parse::<IssueRef>().is_err());
        assert!("owner/repo#abc".parse::<IssueRef>().is_err());
    }

    #[test]
    fn url_generation() {
        let r = IssueRef {
            owner: "octocat".into(),
            repo: "hello-world".into(),
            number: 42,
        };
        assert_eq!(r.url(), "https://github.com/octocat/hello-world/issues/42");
    }
}
