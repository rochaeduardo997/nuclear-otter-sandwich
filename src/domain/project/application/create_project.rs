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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::mocks::project_repository::FakeProjectRepository;

    #[test]
    fn creates_project_and_persists_in_repository() {
        let repo = Arc::new(FakeProjectRepository::new());
        let use_case = SCreateProjectUseCase::new(repo.clone());
        let session_id = uuid::Uuid::new_v4();

        let input = SCreateProjectInput {
            session_id,
            user_id: None,
            name: "my-python-app".to_string(),
            language: ELanguage::PY,
            folders: vec![],
        };

        let project = use_case.execute(input).expect("should create project");

        assert_eq!(project.name, "my-python-app");
        assert_eq!(project.session_id, session_id);
        assert_eq!(project.language, ELanguage::PY);
        assert_eq!(repo.count(), 1);
    }

    #[test]
    fn returns_error_when_repository_fails() {
        let repo = Arc::new(FakeProjectRepository::failing());
        let use_case = SCreateProjectUseCase::new(repo);

        let input = SCreateProjectInput {
            session_id: uuid::Uuid::new_v4(),
            user_id: None,
            name: "my-python-app".to_string(),
            language: ELanguage::PY,
            folders: vec![],
        };

        let result = use_case.execute(input);

        assert!(result.is_err());
    }
}
