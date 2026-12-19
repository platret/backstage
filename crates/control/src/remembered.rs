use super::Controller;
use backstage_core::process::Group;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remembered {
    pub generation: String,
    pub left: Option<(String, Group)>,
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
        for Remembered { generation, left } in ask(&unknown) {
            let noted = left.is_none_or(|(boot, group)| self.note_left(&boot, group).is_ok());
            if noted && unknown.contains(&generation) {
                let _ = self.clear_if(&generation);
            }
        }
    }
}
