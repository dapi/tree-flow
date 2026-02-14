#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageKind {
    Spec,
    Arch,
    Plan,
    Impl,
    Review,
}

impl StageKind {
    pub const ALL: [StageKind; 5] = [
        StageKind::Spec,
        StageKind::Arch,
        StageKind::Plan,
        StageKind::Impl,
        StageKind::Review,
    ];

    pub fn label_prefix(&self) -> &'static str {
        match self {
            StageKind::Spec => "stage:spec",
            StageKind::Arch => "stage:arch",
            StageKind::Plan => "stage:plan",
            StageKind::Impl => "stage:impl",
            StageKind::Review => "stage:review",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageStatus {
    NotStarted,
    InProgress,
    Done,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stages([StageStatus; 5]);

impl Stages {
    pub fn from_labels(labels: &[String]) -> Self {
        let mut statuses = [StageStatus::NotStarted; 5];

        for (i, kind) in StageKind::ALL.iter().enumerate() {
            let prefix = kind.label_prefix();
            let done_label = format!("{}:done", prefix);
            let wip_label = format!("{}:wip", prefix);

            if labels.iter().any(|l| l == &done_label) {
                statuses[i] = StageStatus::Done;
            } else if labels.iter().any(|l| l == &wip_label) {
                statuses[i] = StageStatus::InProgress;
            }
        }

        Stages(statuses)
    }

    pub fn get(&self, kind: StageKind) -> StageStatus {
        self.0[kind as usize]
    }

    pub fn as_slice(&self) -> &[StageStatus; 5] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_labels_means_all_not_started() {
        let stages = Stages::from_labels(&[]);
        for kind in StageKind::ALL {
            assert_eq!(stages.get(kind), StageStatus::NotStarted);
        }
    }

    #[test]
    fn wip_label_means_in_progress() {
        let labels = vec!["stage:spec:wip".to_string()];
        let stages = Stages::from_labels(&labels);
        assert_eq!(stages.get(StageKind::Spec), StageStatus::InProgress);
        assert_eq!(stages.get(StageKind::Arch), StageStatus::NotStarted);
    }

    #[test]
    fn done_label_means_done() {
        let labels = vec![
            "stage:spec:done".to_string(),
            "stage:arch:done".to_string(),
        ];
        let stages = Stages::from_labels(&labels);
        assert_eq!(stages.get(StageKind::Spec), StageStatus::Done);
        assert_eq!(stages.get(StageKind::Arch), StageStatus::Done);
        assert_eq!(stages.get(StageKind::Plan), StageStatus::NotStarted);
    }

    #[test]
    fn done_overrides_wip() {
        let labels = vec![
            "stage:impl:wip".to_string(),
            "stage:impl:done".to_string(),
        ];
        let stages = Stages::from_labels(&labels);
        assert_eq!(stages.get(StageKind::Impl), StageStatus::Done);
    }

    #[test]
    fn mixed_stages() {
        let labels = vec![
            "stage:spec:done".to_string(),
            "stage:arch:done".to_string(),
            "stage:plan:wip".to_string(),
            "bug".to_string(),
            "enhancement".to_string(),
        ];
        let stages = Stages::from_labels(&labels);
        assert_eq!(stages.get(StageKind::Spec), StageStatus::Done);
        assert_eq!(stages.get(StageKind::Arch), StageStatus::Done);
        assert_eq!(stages.get(StageKind::Plan), StageStatus::InProgress);
        assert_eq!(stages.get(StageKind::Impl), StageStatus::NotStarted);
        assert_eq!(stages.get(StageKind::Review), StageStatus::NotStarted);
    }
}
