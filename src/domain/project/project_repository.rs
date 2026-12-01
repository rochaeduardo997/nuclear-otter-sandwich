use async_trait::async_trait;

use crate::domain::project::entity::project::SProject;
use crate::domain::project::value_object::file::SFile;
use crate::domain::project::value_object::folder_listing::{SFolderListing, SProjectMeta};

#[async_trait]
pub trait IProjectRepository: Send + Sync {
    async fn create(
        &self,
        project: SProject,
        session_id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
    ) -> Result<SProject, anyhow::Error>;

    async fn update(
        &self,
        project: SProject,
        session_id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
    ) -> Result<SProject, anyhow::Error>;

    async fn find_by_id(&self, project_id: uuid::Uuid) -> Result<Option<SProject>, anyhow::Error>;

    async fn find_meta_by_id(
        &self,
        project_id: uuid::Uuid,
    ) -> Result<Option<SProjectMeta>, anyhow::Error>;

    /// Immediate children of a folder (`None` = project root). Files omit `content`.
    async fn list_children(
        &self,
        project_id: uuid::Uuid,
        folder_id: Option<uuid::Uuid>,
    ) -> Result<SFolderListing, anyhow::Error>;

    async fn get_file(
        &self,
        project_id: uuid::Uuid,
        file_id: uuid::Uuid,
    ) -> Result<Option<SFile>, anyhow::Error>;
}
