use std::collections::HashMap;
use std::sync::Mutex;

use uuid::Uuid;

use crate::domain::project::entity::project::SProject;
use crate::domain::project::project_repository::IProjectRepository;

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

impl IProjectRepository for FakeProjectRepository {
    fn create(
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

    fn update(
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

    fn find_by_id(&self, project_id: Uuid) -> Result<Option<SProject>, anyhow::Error> {
        if self.should_fail {
            return Err(anyhow::anyhow!("database unavailable"));
        }
        Ok(self.projects.lock().unwrap().get(&project_id).cloned())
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

    #[test]
    fn create_persists_project_and_find_by_id_returns_it() {
        let repo = FakeProjectRepository::new();
        let project = sample_project("alpha");
        let session_id = project.session_id;
        let user_id = Uuid::new_v4();

        let created = repo
            .create(project.clone(), session_id, Some(user_id))
            .expect("create should succeed");

        assert_eq!(created.id, project.id);
        assert_eq!(repo.count(), 1);

        let found = repo
            .find_by_id(project.id)
            .expect("find_by_id should succeed")
            .expect("project should exist");
        assert_eq!(found.name, "alpha");
        assert_eq!(found.language, ELanguage::PY);
    }

    #[test]
    fn create_returns_error_when_failing() {
        let repo = FakeProjectRepository::failing();
        let project = sample_project("alpha");

        let result = repo.create(project, Uuid::new_v4(), None);

        assert!(result.is_err());
        assert_eq!(repo.count(), 0);
    }

    #[test]
    fn update_replaces_existing_project() {
        let original = sample_project("old");
        let repo = FakeProjectRepository::with_projects(vec![original.clone()]);
        let mut updated = original.clone();
        updated.name = "new".to_string();
        updated.language = ELanguage::NODEJS;

        let result = repo
            .update(updated.clone(), updated.session_id, None)
            .expect("update should succeed");

        assert_eq!(result.name, "new");
        assert_eq!(result.language, ELanguage::NODEJS);
        assert_eq!(repo.count(), 1);

        let stored = repo.find_by_id(original.id).unwrap().unwrap();
        assert_eq!(stored.name, "new");
        assert_eq!(stored.language, ELanguage::NODEJS);
    }

    #[test]
    fn update_inserts_when_project_did_not_exist() {
        let repo = FakeProjectRepository::new();
        let project = sample_project("brand-new");

        repo.update(project.clone(), project.session_id, None)
            .expect("update should upsert");

        assert_eq!(repo.count(), 1);
        assert_eq!(
            repo.find_by_id(project.id).unwrap().unwrap().name,
            "brand-new"
        );
    }

    #[test]
    fn update_returns_error_when_failing() {
        let repo = FakeProjectRepository::failing();
        let project = sample_project("alpha");

        let result = repo.update(project, Uuid::new_v4(), None);

        assert!(result.is_err());
    }

    #[test]
    fn find_by_id_returns_none_when_missing() {
        let repo = FakeProjectRepository::new();

        let found = repo
            .find_by_id(Uuid::new_v4())
            .expect("find_by_id should succeed");

        assert!(found.is_none());
    }

    #[test]
    fn find_by_id_returns_error_when_failing() {
        let repo = FakeProjectRepository::failing();

        let result = repo.find_by_id(Uuid::new_v4());

        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("database unavailable")
        );
    }

    #[test]
    fn with_projects_seeds_initial_state() {
        let first = sample_project("one");
        let second = sample_project("two");
        let repo = FakeProjectRepository::with_projects(vec![first.clone(), second.clone()]);

        assert_eq!(repo.count(), 2);
        assert!(repo.find_by_id(first.id).unwrap().is_some());
        assert!(repo.find_by_id(second.id).unwrap().is_some());
    }
}
