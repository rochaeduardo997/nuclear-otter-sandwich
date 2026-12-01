use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use uuid::Uuid;

use crate::domain::project::entity::project::SProject;
use crate::domain::project::project_repository::IProjectRepository;
use crate::domain::project::value_object::file::SFile;
use crate::domain::project::value_object::folder::SFolder;
use crate::domain::project::value_object::folder_listing::{
    SFileSummary, SFolderListing, SFolderSummary, SProjectMeta,
};

pub struct FakeProjectRepository {
    projects: Mutex<HashMap<Uuid, SProject>>,
    should_fail: bool,
}

impl FakeProjectRepository {
    pub fn new() -> Self {
        Self {
            projects: Mutex::new(HashMap::new()),
            should_fail: false,
        }
    }

    pub fn with_projects(initial: Vec<SProject>) -> Self {
        let mut map = HashMap::new();
        for project in initial {
            map.insert(project.id, project);
        }
        Self {
            projects: Mutex::new(map),
            should_fail: false,
        }
    }

    pub fn failing() -> Self {
        Self {
            projects: Mutex::new(HashMap::new()),
            should_fail: true,
        }
    }

    pub fn count(&self) -> usize {
        self.projects.lock().unwrap().len()
    }
}

fn find_folder<'a>(folders: &'a [SFolder], folder_id: Uuid) -> Option<&'a SFolder> {
    for folder in folders {
        if folder.id == folder_id {
            return Some(folder);
        }
        if let Some(found) = find_folder(&folder.folder, folder_id) {
            return Some(found);
        }
    }
    None
}

fn find_file_in_folders(folders: &[SFolder], file_id: Uuid) -> Option<SFile> {
    for folder in folders {
        if let Some(file) = folder.files.iter().find(|f| f.id == file_id) {
            return Some(file.clone());
        }
        if let Some(file) = find_file_in_folders(&folder.folder, file_id) {
            return Some(file);
        }
    }
    None
}

fn listing_from_folders(folders: &[SFolder]) -> SFolderListing {
    SFolderListing {
        folders: folders
            .iter()
            .map(|folder| SFolderSummary {
                id: folder.id,
                name: folder.name.clone(),
                path: folder.path.clone(),
            })
            .collect(),
        files: Vec::new(),
    }
}

fn listing_from_folder(folder: &SFolder) -> SFolderListing {
    SFolderListing {
        folders: folder
            .folder
            .iter()
            .map(|child| SFolderSummary {
                id: child.id,
                name: child.name.clone(),
                path: child.path.clone(),
            })
            .collect(),
        files: folder
            .files
            .iter()
            .map(|file| SFileSummary {
                id: file.id,
                name: file.name.clone(),
                path: file.path.clone(),
                size: file.size,
            })
            .collect(),
    }
}

#[async_trait]
impl IProjectRepository for FakeProjectRepository {
    async fn create(
        &self,
        project: SProject,
        _session_id: Uuid,
        _user_id: Option<Uuid>,
    ) -> Result<SProject, anyhow::Error> {
        if self.should_fail {
            return Err(anyhow::anyhow!("database unavailable"));
        }
        self.projects
            .lock()
            .unwrap()
            .insert(project.id, project.clone());
        Ok(project)
    }

    async fn update(
        &self,
        project: SProject,
        _session_id: Uuid,
        _user_id: Option<Uuid>,
    ) -> Result<SProject, anyhow::Error> {
        if self.should_fail {
            return Err(anyhow::anyhow!("database unavailable"));
        }
        self.projects
            .lock()
            .unwrap()
            .insert(project.id, project.clone());
        Ok(project)
    }

    async fn find_by_id(&self, project_id: Uuid) -> Result<Option<SProject>, anyhow::Error> {
        if self.should_fail {
            return Err(anyhow::anyhow!("database unavailable"));
        }
        Ok(self.projects.lock().unwrap().get(&project_id).cloned())
    }

    async fn find_meta_by_id(
        &self,
        project_id: Uuid,
    ) -> Result<Option<SProjectMeta>, anyhow::Error> {
        if self.should_fail {
            return Err(anyhow::anyhow!("database unavailable"));
        }
        Ok(self.projects.lock().unwrap().get(&project_id).map(|p| {
            SProjectMeta {
                id: p.id,
                session_id: p.session_id,
                name: p.name.clone(),
                language: p.language.clone(),
            }
        }))
    }

    async fn list_children(
        &self,
        project_id: Uuid,
        folder_id: Option<Uuid>,
    ) -> Result<SFolderListing, anyhow::Error> {
        if self.should_fail {
            return Err(anyhow::anyhow!("database unavailable"));
        }
        let projects = self.projects.lock().unwrap();
        let Some(project) = projects.get(&project_id) else {
            return Ok(SFolderListing {
                folders: vec![],
                files: vec![],
            });
        };

        match folder_id {
            None => Ok(listing_from_folders(&project.folders)),
            Some(id) => match find_folder(&project.folders, id) {
                Some(folder) => Ok(listing_from_folder(folder)),
                None => Ok(SFolderListing {
                    folders: vec![],
                    files: vec![],
                }),
            },
        }
    }

    async fn get_file(
        &self,
        project_id: Uuid,
        file_id: Uuid,
    ) -> Result<Option<SFile>, anyhow::Error> {
        if self.should_fail {
            return Err(anyhow::anyhow!("database unavailable"));
        }
        Ok(self
            .projects
            .lock()
            .unwrap()
            .get(&project_id)
            .and_then(|project| find_file_in_folders(&project.folders, file_id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::value_object::language::ELanguage;

    fn sample_project(name: &str) -> SProject {
        SProject {
            id: Uuid::new_v4(),
            session_id: Uuid::new_v4(),
            name: name.to_string(),
            language: ELanguage::PY,
            folders: vec![],
        }
    }

    fn sample_tree() -> SProject {
        let nested_id = Uuid::new_v4();
        let file_id = Uuid::new_v4();
        SProject {
            id: Uuid::new_v4(),
            session_id: Uuid::new_v4(),
            name: "tree".to_string(),
            language: ELanguage::PY,
            folders: vec![SFolder {
                id: Uuid::new_v4(),
                name: "src".to_string(),
                path: "src".to_string(),
                folder: vec![SFolder {
                    id: nested_id,
                    name: "lib".to_string(),
                    path: "src/lib".to_string(),
                    folder: vec![],
                    files: vec![SFile {
                        id: file_id,
                        name: "util.py".to_string(),
                        size: 3,
                        content: "x=1".to_string(),
                        path: "src/lib/util.py".to_string(),
                    }],
                }],
                files: vec![SFile {
                    id: Uuid::new_v4(),
                    name: "main.py".to_string(),
                    size: 12,
                    content: "print('hi')".to_string(),
                    path: "src/main.py".to_string(),
                }],
            }],
        }
    }

    #[tokio::test]
    async fn create_persists_project_and_find_by_id_returns_it() {
        let repo = FakeProjectRepository::new();
        let project = sample_project("alpha");
        let session_id = project.session_id;
        let user_id = Uuid::new_v4();

        let created = repo
            .create(project.clone(), session_id, Some(user_id))
            .await
            .expect("create should succeed");

        assert_eq!(created.id, project.id);
        assert_eq!(repo.count(), 1);

        let found = repo
            .find_by_id(project.id)
            .await
            .expect("find_by_id should succeed")
            .expect("project should exist");
        assert_eq!(found.name, "alpha");
        assert_eq!(found.language, ELanguage::PY);
    }

    #[tokio::test]
    async fn create_returns_error_when_failing() {
        let repo = FakeProjectRepository::failing();
        let project = sample_project("alpha");

        let result = repo.create(project, Uuid::new_v4(), None).await;

        assert!(result.is_err());
        assert_eq!(repo.count(), 0);
    }

    #[tokio::test]
    async fn update_replaces_existing_project() {
        let original = sample_project("old");
        let repo = FakeProjectRepository::with_projects(vec![original.clone()]);
        let mut updated = original.clone();
        updated.name = "new".to_string();
        updated.language = ELanguage::NODEJS;

        let result = repo
            .update(updated.clone(), updated.session_id, None)
            .await
            .expect("update should succeed");

        assert_eq!(result.name, "new");
        assert_eq!(result.language, ELanguage::NODEJS);
        assert_eq!(repo.count(), 1);

        let stored = repo.find_by_id(original.id).await.unwrap().unwrap();
        assert_eq!(stored.name, "new");
        assert_eq!(stored.language, ELanguage::NODEJS);
    }

    #[tokio::test]
    async fn update_inserts_when_project_did_not_exist() {
        let repo = FakeProjectRepository::new();
        let project = sample_project("brand-new");

        repo.update(project.clone(), project.session_id, None)
            .await
            .expect("update should upsert");

        assert_eq!(repo.count(), 1);
        assert_eq!(
            repo.find_by_id(project.id).await.unwrap().unwrap().name,
            "brand-new"
        );
    }

    #[tokio::test]
    async fn update_returns_error_when_failing() {
        let repo = FakeProjectRepository::failing();
        let project = sample_project("alpha");

        let result = repo.update(project, Uuid::new_v4(), None).await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn find_by_id_returns_none_when_missing() {
        let repo = FakeProjectRepository::new();

        let found = repo
            .find_by_id(Uuid::new_v4())
            .await
            .expect("find_by_id should succeed");

        assert!(found.is_none());
    }

    #[tokio::test]
    async fn find_by_id_returns_error_when_failing() {
        let repo = FakeProjectRepository::failing();

        let result = repo.find_by_id(Uuid::new_v4()).await;

        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("database unavailable")
        );
    }

    #[tokio::test]
    async fn with_projects_seeds_initial_state() {
        let first = sample_project("one");
        let second = sample_project("two");
        let repo = FakeProjectRepository::with_projects(vec![first.clone(), second.clone()]);

        assert_eq!(repo.count(), 2);
        assert!(repo.find_by_id(first.id).await.unwrap().is_some());
        assert!(repo.find_by_id(second.id).await.unwrap().is_some());
    }

    #[tokio::test]
    async fn find_meta_by_id_returns_metadata_without_folders() {
        let project = sample_tree();
        let repo = FakeProjectRepository::with_projects(vec![project.clone()]);

        let meta = repo
            .find_meta_by_id(project.id)
            .await
            .unwrap()
            .expect("meta should exist");

        assert_eq!(meta.id, project.id);
        assert_eq!(meta.name, "tree");
        assert_eq!(meta.language, ELanguage::PY);
    }

    #[tokio::test]
    async fn list_children_returns_root_folders_without_file_content() {
        let project = sample_tree();
        let repo = FakeProjectRepository::with_projects(vec![project.clone()]);

        let listing = repo.list_children(project.id, None).await.unwrap();

        assert_eq!(listing.folders.len(), 1);
        assert_eq!(listing.folders[0].name, "src");
        assert!(listing.files.is_empty());
    }

    #[tokio::test]
    async fn list_children_and_get_file_are_granular() {
        let project = sample_tree();
        let src_id = project.folders[0].id;
        let nested_id = project.folders[0].folder[0].id;
        let file_id = project.folders[0].folder[0].files[0].id;
        let repo = FakeProjectRepository::with_projects(vec![project.clone()]);

        let src_listing = repo.list_children(project.id, Some(src_id)).await.unwrap();
        assert_eq!(src_listing.folders.len(), 1);
        assert_eq!(src_listing.files.len(), 1);
        assert_eq!(src_listing.files[0].name, "main.py");

        let nested_listing = repo
            .list_children(project.id, Some(nested_id))
            .await
            .unwrap();
        assert_eq!(nested_listing.files.len(), 1);
        assert_eq!(nested_listing.files[0].id, file_id);

        let file = repo
            .get_file(project.id, file_id)
            .await
            .unwrap()
            .expect("file should exist");
        assert_eq!(file.content, "x=1");
    }
}
