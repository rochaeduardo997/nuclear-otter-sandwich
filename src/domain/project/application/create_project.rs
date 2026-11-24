use std::sync::Arc;

use crate::domain::project::entity::project::SProject;
use crate::domain::project::project_repository::IProjectRepository;
use crate::domain::project::value_object::folder::SFolder;
use crate::domain::project::value_object::language::ELanguage;

#[derive(Debug, Clone)]
pub struct SCreateProjectInput {
    pub session_id: uuid::Uuid,
    pub user_id: Option<uuid::Uuid>,
    pub name: String,
    pub language: ELanguage,
    pub folders: Vec<SFolder>,
}

pub struct SCreateProjectUseCase {
    project_repo: Arc<dyn IProjectRepository>,
}

impl SCreateProjectUseCase {
    pub fn new(project_repo: Arc<dyn IProjectRepository>) -> Self {
        Self { project_repo }
    }

    pub fn execute(&self, input: SCreateProjectInput) -> Result<SProject, anyhow::Error> {
        let project = SProject {
            id: uuid::Uuid::new_v4(),
            session_id: input.session_id,
            name: input.name,
            language: input.language,
            folders: input.folders,
        };

        self.project_repo
            .create(project, input.session_id, input.user_id)
    }
}
