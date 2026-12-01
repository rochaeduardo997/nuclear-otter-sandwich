use uuid::Uuid;

use crate::domain::project::entity::project::SProject;
use crate::domain::project::value_object::folder::SFolder;
use crate::domain::project::value_object::folder_listing::SProjectMeta;
use crate::domain::project::value_object::language::ELanguage;
use crate::infra::diesel::schema::projects;

#[derive(Debug, Clone, ::diesel::Queryable, ::diesel::Selectable, ::diesel::Insertable)]
#[diesel(table_name = projects)]
pub struct ProjectRow {
    pub id: String,
    pub session_id: String,
    pub user_id: Option<String>,
    pub name: String,
    pub language: String,
    pub created_at: String,
    pub updated_at: String,
}

impl ProjectRow {
    pub fn try_into_meta(self) -> Result<SProjectMeta, anyhow::Error> {
        Ok(SProjectMeta {
            id: Uuid::parse_str(&self.id)?,
            session_id: Uuid::parse_str(&self.session_id)?,
            name: self.name,
            language: ELanguage::parse(&self.language)?,
        })
    }

    pub fn try_into_project(self, folders: Vec<SFolder>) -> Result<SProject, anyhow::Error> {
        Ok(SProject {
            id: Uuid::parse_str(&self.id)?,
            session_id: Uuid::parse_str(&self.session_id)?,
            name: self.name,
            language: ELanguage::parse(&self.language)?,
            folders,
        })
    }
}
