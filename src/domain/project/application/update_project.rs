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

    pub async fn execute(&self, input: SUpdateProjectInput) -> Result<SProject, anyhow::Error> {
        let existing = self
            .project_repo
            .find_meta_by_id(input.project_id)
            .await?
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
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::mocks::project_repository::FakeProjectRepository;

    fn sample_project() -> SProject {
        SProject {
            id: uuid::Uuid::new_v4(),
            session_id: uuid::Uuid::new_v4(),
            name: "old-name".to_string(),
            language: ELanguage::PY,
            folders: vec![],
        }
    }

    #[tokio::test]
    async fn updates_existing_project() {
        let project = sample_project();
        let project_id = project.id;
        let repo = Arc::new(FakeProjectRepository::with_projects(vec![project]));
        let use_case = SUpdateProjectUseCase::new(repo.clone());
        let new_session_id = uuid::Uuid::new_v4();

        let updated = use_case
            .execute(SUpdateProjectInput {
                project_id,
                session_id: new_session_id,
                user_id: None,
                name: "new-name".to_string(),
                language: ELanguage::NODEJS,
                folders: vec![],
            })
            .await
            .expect("should update project");

        assert_eq!(updated.id, project_id);
        assert_eq!(updated.name, "new-name");
        assert_eq!(updated.session_id, new_session_id);
        assert_eq!(updated.language, ELanguage::NODEJS);
        assert_eq!(repo.count(), 1);
    }

    #[tokio::test]
    async fn returns_error_when_project_does_not_exist() {
        let repo = Arc::new(FakeProjectRepository::new());
        let use_case = SUpdateProjectUseCase::new(repo);

        let result = use_case
            .execute(SUpdateProjectInput {
                project_id: uuid::Uuid::new_v4(),
                session_id: uuid::Uuid::new_v4(),
                user_id: None,
                name: "new-name".to_string(),
                language: ELanguage::PY,
                folders: vec![],
            })
            .await;

        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("project not found")
        );
    }

    #[tokio::test]
    async fn returns_error_when_repository_fails() {
        let repo = Arc::new(FakeProjectRepository::failing());
        let use_case = SUpdateProjectUseCase::new(repo);

        let result = use_case
            .execute(SUpdateProjectInput {
                project_id: uuid::Uuid::new_v4(),
                session_id: uuid::Uuid::new_v4(),
                user_id: None,
                name: "new-name".to_string(),
                language: ELanguage::PY,
                folders: vec![],
            })
            .await;

        assert!(result.is_err());
    }
}
