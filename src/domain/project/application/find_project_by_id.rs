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

    pub async fn execute(
        &self,
        project_id: uuid::Uuid,
    ) -> Result<Option<SProject>, anyhow::Error> {
        self.project_repo.find_by_id(project_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::value_object::language::ELanguage;
    use crate::shared::mocks::project_repository::FakeProjectRepository;

    fn sample_project() -> SProject {
        SProject {
            id: uuid::Uuid::new_v4(),
            session_id: uuid::Uuid::new_v4(),
            name: "demo".to_string(),
            language: ELanguage::PY,
            folders: vec![],
        }
    }

    #[tokio::test]
    async fn returns_project_when_found() {
        let project = sample_project();
        let repo = Arc::new(FakeProjectRepository::with_projects(vec![project.clone()]));
        let use_case = SFindProjectByIdUseCase::new(repo);

        let found = use_case
            .execute(project.id)
            .await
            .expect("should find project")
            .expect("project should exist");

        assert_eq!(found.id, project.id);
        assert_eq!(found.name, "demo");
        assert_eq!(found.language, ELanguage::PY);
    }

    #[tokio::test]
    async fn returns_none_when_project_does_not_exist() {
        let repo = Arc::new(FakeProjectRepository::new());
        let use_case = SFindProjectByIdUseCase::new(repo);

        let found = use_case
            .execute(uuid::Uuid::new_v4())
            .await
            .expect("should not error");

        assert!(found.is_none());
    }

    #[tokio::test]
    async fn returns_error_when_repository_fails() {
        let repo = Arc::new(FakeProjectRepository::failing());
        let use_case = SFindProjectByIdUseCase::new(repo);

        let result = use_case.execute(uuid::Uuid::new_v4()).await;

        assert!(result.is_err());
    }
}
