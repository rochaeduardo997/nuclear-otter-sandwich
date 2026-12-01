use uuid::Uuid;

use crate::domain::project::value_object::file::SFile;
use crate::domain::project::value_object::folder_listing::SFileSummary;
use crate::infra::diesel::schema::files;

#[derive(Debug, Clone, ::diesel::Queryable, ::diesel::Selectable, ::diesel::Insertable)]
#[diesel(table_name = files)]
pub struct FileRow {
    pub id: String,
    pub project_id: String,
    pub folder_id: String,
    pub name: String,
    pub path: String,
    pub size: i32,
    pub content: String,
}

impl FileRow {
    pub fn from_domain(project_id: &str, folder_id: &str, file: &SFile) -> Self {
        Self {
            id: file.id.to_string(),
            project_id: project_id.to_string(),
            folder_id: folder_id.to_string(),
            name: file.name.clone(),
            path: file.path.clone(),
            size: file.size as i32,
            content: file.content.clone(),
        }
    }

    pub fn try_into_file(self) -> Result<SFile, anyhow::Error> {
        Ok(SFile {
            id: Uuid::parse_str(&self.id)?,
            name: self.name,
            size: self.size as u32,
            content: self.content,
            path: self.path,
        })
    }

    pub fn try_into_summary(self) -> Result<SFileSummary, anyhow::Error> {
        Ok(SFileSummary {
            id: Uuid::parse_str(&self.id)?,
            name: self.name,
            path: self.path,
            size: self.size as u32,
        })
    }
}
