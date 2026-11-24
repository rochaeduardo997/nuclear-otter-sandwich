use std::sync::Arc;

use crate::domain::project::entity::project::SProject;
use crate::domain::project::project_repository::IProjectRepository;
use crate::domain::project::value_object::folder::SFolder;
use crate::domain::project::value_object::language::ELanguage;

#[derive(Debug, Clone)]
pub struct SUpdateProjectInput {
    pub project_id: uuid::Uuid,
    pub session_id: uuid::Uuid,
    pub user_id: Option<uuid::Uuid>,
    pub name: String,
    pub language: ELanguage,
    pub folders: Vec<SFolder>,
}

pub struct SUpdateProjectUseCase {
    project_repo: Arc<dyn IProjectRepository>,
}

impl SUpdateProjectUseCase {
    pub fn new(project_repo: Arc<dyn IProjectRepository>) -> Self {
        Self { project_repo }
    }

    pub fn execute(&self, input: SUpdateProjectInput) -> Result<SProject, anyhow::Error> {
        let existing = self
            .project_repo
            .find_by_id(input.project_id)?
            .ok_or_else(|| anyhow::anyhow!("project not found"))?;

        let updated = SProject {
            id: existing.id,
            session_id: input.session_id,
            name: input.name,
            language: input.language,
            folders: input.folders,
        };

        self.project_repo
            .update(updated, input.session_id, input.user_id)
    }
}
