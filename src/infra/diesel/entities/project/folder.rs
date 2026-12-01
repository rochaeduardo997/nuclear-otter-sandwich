use std::collections::HashMap;

use uuid::Uuid;

use crate::domain::project::value_object::file::SFile;
use crate::domain::project::value_object::folder::SFolder;
use crate::domain::project::value_object::folder_listing::SFolderSummary;
use crate::infra::diesel::entities::project::file::FileRow;
use crate::infra::diesel::schema::folders;

#[derive(Debug, Clone, ::diesel::Queryable, ::diesel::Selectable, ::diesel::Insertable)]
#[diesel(table_name = folders)]
pub struct FolderRow {
    pub id: String,
    pub project_id: String,
    pub parent_id: Option<String>,
    pub name: String,
    pub path: String,
}

impl FolderRow {
    pub fn try_into_summary(self) -> Result<SFolderSummary, anyhow::Error> {
        Ok(SFolderSummary {
            id: Uuid::parse_str(&self.id)?,
            name: self.name,
            path: self.path,
        })
    }
}

pub fn flatten_tree(
    project_id: &str,
    folders: &[SFolder],
    parent_id: Option<&str>,
    out_folders: &mut Vec<FolderRow>,
    out_files: &mut Vec<FileRow>,
) {
    for folder in folders {
        let folder_id = folder.id.to_string();
        out_folders.push(FolderRow {
            id: folder_id.clone(),
            project_id: project_id.to_string(),
            parent_id: parent_id.map(str::to_string),
            name: folder.name.clone(),
            path: folder.path.clone(),
        });

        for file in &folder.files {
            out_files.push(FileRow::from_domain(project_id, &folder_id, file));
        }

        flatten_tree(
            project_id,
            &folder.folder,
            Some(&folder_id),
            out_folders,
            out_files,
        );
    }
}

pub fn build_tree(
    folders: Vec<FolderRow>,
    files: Vec<FileRow>,
) -> Result<Vec<SFolder>, anyhow::Error> {
    let mut files_by_folder: HashMap<String, Vec<SFile>> = HashMap::new();
    for file in files {
        files_by_folder
            .entry(file.folder_id.clone())
            .or_default()
            .push(file.try_into_file()?);
    }

    let mut children_by_parent: HashMap<Option<String>, Vec<FolderRow>> = HashMap::new();
    for folder in folders {
        children_by_parent
            .entry(folder.parent_id.clone())
            .or_default()
            .push(folder);
    }

    fn build_level(
        parent_id: Option<String>,
        children_by_parent: &HashMap<Option<String>, Vec<FolderRow>>,
        files_by_folder: &mut HashMap<String, Vec<SFile>>,
    ) -> Result<Vec<SFolder>, anyhow::Error> {
        let Some(children) = children_by_parent.get(&parent_id) else {
            return Ok(vec![]);
        };

        let mut result = Vec::with_capacity(children.len());
        for child in children {
            let nested = build_level(
                Some(child.id.clone()),
                children_by_parent,
                files_by_folder,
            )?;
            let files = files_by_folder.remove(&child.id).unwrap_or_default();
            result.push(SFolder {
                id: Uuid::parse_str(&child.id)?,
                name: child.name.clone(),
                path: child.path.clone(),
                folder: nested,
                files,
            });
        }
        Ok(result)
    }

    build_level(None, &children_by_parent, &mut files_by_folder)
}
