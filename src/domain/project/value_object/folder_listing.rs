use crate::domain::project::value_object::language::ELanguage;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SProjectMeta {
    pub id: uuid::Uuid,
    pub session_id: uuid::Uuid,
    pub name: String,
    pub language: ELanguage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SFolderSummary {
    pub id: uuid::Uuid,
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SFileSummary {
    pub id: uuid::Uuid,
    pub name: String,
    pub path: String,
    pub size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SFolderListing {
    pub folders: Vec<SFolderSummary>,
    pub files: Vec<SFileSummary>,
}
