use super::Controller;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remembered {
    pub generation: String,
    pub group: Option<i32>,
}

pub(crate) type AskHelper = Arc<dyn Fn(&[String]) -> Vec<Remembered> + Send + Sync>;

impl Controller {
    #[must_use]
    pub fn asking_helper(
        mut self,
        ask: impl Fn(&[String]) -> Vec<Remembered> + Send + Sync + 'static,
    ) -> Self {
        self.ask_helper = Some(Arc::new(ask));
        self
    }

    pub(crate) fn settle_remembered(&self) {
        let Some(ask) = &self.ask_helper else {
            return;
        };
        let unknown = self.unresolved().unwrap_or_default();
        if unknown.is_empty() {
            return;
        }
        for Remembered { generation, group } in ask(&unknown) {
            let noted = group.is_none_or(|group| self.note_run_group(group).is_ok());
            if noted && unknown.contains(&generation) {
                let _ = self.clear_if(&generation);
            }
        }
    }
}
