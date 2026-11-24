use std::sync::Arc;

use crate::domain::project::entity::project::SProject;
use crate::domain::project::project_repository::IProjectRepository;

pub struct SFindProjectByIdUseCase {
    project_repo: Arc<dyn IProjectRepository>,
}

impl SFindProjectByIdUseCase {
    pub fn new(project_repo: Arc<dyn IProjectRepository>) -> Self {
        Self { project_repo }
    }

    pub fn execute(&self, project_id: uuid::Uuid) -> Result<Option<SProject>, anyhow::Error> {
        self.project_repo.find_by_id(project_id)
    }
}
