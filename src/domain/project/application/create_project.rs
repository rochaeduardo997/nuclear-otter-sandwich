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

    pub async fn execute(&self, input: SCreateProjectInput) -> Result<SProject, anyhow::Error> {
        let project = SProject {
            id: uuid::Uuid::new_v4(),
            session_id: input.session_id,
            name: input.name,
            language: input.language,
            folders: input.folders,
        };

        self.project_repo
            .create(project, input.session_id, input.user_id)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::value_object::file::SFile;
    use crate::shared::mocks::project_repository::FakeProjectRepository;

    fn sample_folder() -> SFolder {
        SFolder {
            id: uuid::Uuid::new_v4(),
            name: "src".to_string(),
            folder: vec![],
            files: vec![SFile {
                id: uuid::Uuid::new_v4(),
                name: "main.py".to_string(),
                size: 12,
                content: "print('hi')".to_string(),
                path: "src/main.py".to_string(),
            }],
            path: "src".to_string(),
        }
    }

    #[tokio::test]
    async fn creates_project_and_persists_in_repository() {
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

        let project = use_case
            .execute(input)
            .await
            .expect("should create project");

        assert_eq!(project.name, "my-python-app");
        assert_eq!(project.session_id, session_id);
        assert_eq!(project.language, ELanguage::PY);
        assert!(project.folders.is_empty());
        assert_eq!(repo.count(), 1);

        let stored = repo
            .find_by_id(project.id)
            .await
            .expect("find_by_id should succeed")
            .expect("created project should be stored");
        assert_eq!(stored.id, project.id);
        assert_eq!(stored.name, "my-python-app");
        assert_eq!(stored.session_id, session_id);
        assert_eq!(stored.language, ELanguage::PY);
    }

    #[tokio::test]
    async fn creates_project_with_folders_and_user_id() {
        let repo = Arc::new(FakeProjectRepository::new());
        let use_case = SCreateProjectUseCase::new(repo.clone());
        let session_id = uuid::Uuid::new_v4();
        let user_id = uuid::Uuid::new_v4();
        let folders = vec![sample_folder()];

        let project = use_case
            .execute(SCreateProjectInput {
                session_id,
                user_id: Some(user_id),
                name: "with-files".to_string(),
                language: ELanguage::NODEJS,
                folders: folders.clone(),
            })
            .await
            .expect("should create project");

        assert_eq!(project.language, ELanguage::NODEJS);
        assert_eq!(project.folders.len(), 1);
        assert_eq!(project.folders[0].name, "src");
        assert_eq!(project.folders[0].files.len(), 1);
        assert_eq!(project.folders[0].files[0].name, "main.py");

        let stored = repo
            .find_by_id(project.id)
            .await
            .expect("find_by_id should succeed")
            .expect("created project should be stored");
        assert_eq!(stored.folders.len(), 1);
        assert_eq!(stored.folders[0].files[0].content, "print('hi')");
        assert_eq!(stored.folders[0].files[0].path, "src/main.py");
    }

    #[tokio::test]
    async fn creates_multiple_projects_with_unique_ids() {
        let repo = Arc::new(FakeProjectRepository::new());
        let use_case = SCreateProjectUseCase::new(repo.clone());
        let session_id = uuid::Uuid::new_v4();

        let first = use_case
            .execute(SCreateProjectInput {
                session_id,
                user_id: None,
                name: "first".to_string(),
                language: ELanguage::PY,
                folders: vec![],
            })
            .await
            .expect("should create first project");
        let second = use_case
            .execute(SCreateProjectInput {
                session_id,
                user_id: None,
                name: "second".to_string(),
                language: ELanguage::CCPP,
                folders: vec![],
            })
            .await
            .expect("should create second project");

        assert_ne!(first.id, second.id);
        assert_eq!(repo.count(), 2);
        assert!(repo.find_by_id(first.id).await.unwrap().is_some());
        assert!(repo.find_by_id(second.id).await.unwrap().is_some());
        assert_eq!(
            repo.find_by_id(first.id).await.unwrap().unwrap().name,
            "first"
        );
        assert_eq!(
            repo.find_by_id(second.id).await.unwrap().unwrap().language,
            ELanguage::CCPP
        );
    }

    #[tokio::test]
    async fn returns_error_when_repository_fails() {
        let repo = Arc::new(FakeProjectRepository::failing());
        let use_case = SCreateProjectUseCase::new(repo.clone());

        let input = SCreateProjectInput {
            session_id: uuid::Uuid::new_v4(),
            user_id: None,
            name: "my-python-app".to_string(),
            language: ELanguage::PY,
            folders: vec![],
        };

        let result = use_case.execute(input).await;

        assert!(result.is_err());
        assert_eq!(repo.count(), 0);
        assert!(
            repo.find_by_id(uuid::Uuid::new_v4())
                .await
                .expect_err("failing repo should error on find")
                .to_string()
                .contains("database unavailable")
        );
    }
}
