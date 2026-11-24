use crate::domain::project::entity::project::SProject;

pub trait IProjectRepository: Send + Sync {
    fn create(
        &self,
        project: SProject,
        session_id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
    ) -> Result<SProject, anyhow::Error>;
    fn update(
        &self,
        project: SProject,
        session_id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
    ) -> Result<SProject, anyhow::Error>;
    fn find_by_id(&self, project_id: uuid::Uuid) -> Result<Option<SProject>, anyhow::Error>;
}
