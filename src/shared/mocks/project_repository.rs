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
