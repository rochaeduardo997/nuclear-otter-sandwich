use ::diesel::prelude::*;
use async_trait::async_trait;
use chrono::Utc;
use uuid::Uuid;

use crate::domain::project::entity::project::SProject;
use crate::domain::project::project_repository::IProjectRepository;
use crate::domain::project::value_object::file::SFile;
use crate::domain::project::value_object::folder::SFolder;
use crate::domain::project::value_object::folder_listing::{SFolderListing, SProjectMeta};
use crate::infra::diesel::db::{AnyConnection, DbPool};
use crate::infra::diesel::entities::{FileRow, FolderRow, ProjectRow, build_tree, flatten_tree};
use crate::infra::diesel::schema::{files, folders, projects};

#[derive(Clone)]
pub struct SqlProjectRepository {
    pool: DbPool,
}

impl SqlProjectRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

fn insert_tree(
    conn: &mut AnyConnection,
    project_id: &str,
    tree: &[SFolder],
) -> Result<(), anyhow::Error> {
    let mut folder_rows = Vec::new();
    let mut file_rows = Vec::new();
    flatten_tree(project_id, tree, None, &mut folder_rows, &mut file_rows);

    for folder in &folder_rows {
        ::diesel::insert_into(folders::table)
            .values(folder)
            .execute(conn)?;
    }

    for file in &file_rows {
        ::diesel::insert_into(files::table)
            .values(file)
            .execute(conn)?;
    }

    Ok(())
}

fn load_tree(conn: &mut AnyConnection, project_id: &str) -> Result<Vec<SFolder>, anyhow::Error> {
    let folder_rows = folders::table
        .filter(folders::project_id.eq(project_id))
        .order(folders::path.asc())
        .select(FolderRow::as_select())
        .load::<FolderRow>(conn)?;

    let file_rows = files::table
        .filter(files::project_id.eq(project_id))
        .order(files::path.asc())
        .select(FileRow::as_select())
        .load::<FileRow>(conn)?;

    build_tree(folder_rows, file_rows)
}

fn replace_tree(
    conn: &mut AnyConnection,
    project_id: &str,
    tree: &[SFolder],
) -> Result<(), anyhow::Error> {
    ::diesel::delete(files::table.filter(files::project_id.eq(project_id))).execute(conn)?;
    ::diesel::delete(folders::table.filter(folders::project_id.eq(project_id))).execute(conn)?;
    insert_tree(conn, project_id, tree)
}

#[async_trait]
impl IProjectRepository for SqlProjectRepository {
    async fn create(
        &self,
        project: SProject,
        session_id: Uuid,
        user_id: Option<Uuid>,
    ) -> Result<SProject, anyhow::Error> {
        let now = Utc::now().to_rfc3339();
        let row = ProjectRow {
            id: project.id.to_string(),
            session_id: session_id.to_string(),
            user_id: user_id.map(|id| id.to_string()),
            name: project.name.clone(),
            language: project.language.as_str().to_string(),
            created_at: now.clone(),
            updated_at: now,
        };
        let folders = project.folders.clone();

        self.pool.with_conn(|conn| {
            conn.transaction(|conn| {
                ::diesel::insert_into(projects::table)
                    .values(&row)
                    .execute(conn)?;
                insert_tree(conn, &row.id, &folders)?;
                Ok::<_, anyhow::Error>(())
            })?;
            Ok(project)
        })
    }

    async fn update(
        &self,
        project: SProject,
        session_id: Uuid,
        user_id: Option<Uuid>,
    ) -> Result<SProject, anyhow::Error> {
        let now = Utc::now().to_rfc3339();
        let project_id = project.id.to_string();
        let session_id = session_id.to_string();
        let user_id = user_id.map(|id| id.to_string());
        let language = project.language.as_str().to_string();
        let name = project.name.clone();
        let folders = project.folders.clone();

        self.pool.with_conn(|conn| {
            conn.transaction(|conn| {
                let updated = ::diesel::update(projects::table.find(&project_id))
                    .set((
                        projects::session_id.eq(&session_id),
                        projects::user_id.eq(&user_id),
                        projects::name.eq(&name),
                        projects::language.eq(&language),
                        projects::updated_at.eq(&now),
                    ))
                    .execute(conn)?;

                if updated == 0 {
                    ::diesel::insert_into(projects::table)
                        .values(ProjectRow {
                            id: project_id.clone(),
                            session_id: session_id.clone(),
                            user_id: user_id.clone(),
                            name: name.clone(),
                            language: language.clone(),
                            created_at: now.clone(),
                            updated_at: now.clone(),
                        })
                        .execute(conn)?;
                }

                replace_tree(conn, &project_id, &folders)?;
                Ok::<_, anyhow::Error>(())
            })?;
            Ok(project)
        })
    }

    async fn find_by_id(&self, project_id: Uuid) -> Result<Option<SProject>, anyhow::Error> {
        let id = project_id.to_string();
        self.pool.with_conn(|conn| {
            let row = projects::table
                .find(&id)
                .select(ProjectRow::as_select())
                .first::<ProjectRow>(conn)
                .optional()?;

            let Some(row) = row else {
                return Ok(None);
            };

            let folders = load_tree(conn, &row.id)?;
            Ok(Some(row.try_into_project(folders)?))
        })
    }

    async fn find_meta_by_id(
        &self,
        project_id: Uuid,
    ) -> Result<Option<SProjectMeta>, anyhow::Error> {
        let id = project_id.to_string();
        self.pool.with_conn(|conn| {
            let row = projects::table
                .find(&id)
                .select(ProjectRow::as_select())
                .first::<ProjectRow>(conn)
                .optional()?;

            row.map(ProjectRow::try_into_meta).transpose()
        })
    }

    async fn list_children(
        &self,
        project_id: Uuid,
        folder_id: Option<Uuid>,
    ) -> Result<SFolderListing, anyhow::Error> {
        let project_id = project_id.to_string();
        let folder_id = folder_id.map(|id| id.to_string());

        self.pool.with_conn(|conn| {
            let folder_rows = if let Some(parent_id) = &folder_id {
                folders::table
                    .filter(folders::project_id.eq(&project_id))
                    .filter(folders::parent_id.eq(parent_id))
                    .order(folders::name.asc())
                    .select(FolderRow::as_select())
                    .load::<FolderRow>(conn)?
            } else {
                folders::table
                    .filter(folders::project_id.eq(&project_id))
                    .filter(folders::parent_id.is_null())
                    .order(folders::name.asc())
                    .select(FolderRow::as_select())
                    .load::<FolderRow>(conn)?
            };

            let file_rows = if let Some(parent_id) = &folder_id {
                files::table
                    .filter(files::project_id.eq(&project_id))
                    .filter(files::folder_id.eq(parent_id))
                    .order(files::name.asc())
                    .select(FileRow::as_select())
                    .load::<FileRow>(conn)?
            } else {
                Vec::new()
            };

            Ok(SFolderListing {
                folders: folder_rows
                    .into_iter()
                    .map(FolderRow::try_into_summary)
                    .collect::<Result<Vec<_>, _>>()?,
                files: file_rows
                    .into_iter()
                    .map(FileRow::try_into_summary)
                    .collect::<Result<Vec<_>, _>>()?,
            })
        })
    }

    async fn get_file(
        &self,
        project_id: Uuid,
        file_id: Uuid,
    ) -> Result<Option<SFile>, anyhow::Error> {
        let project_id = project_id.to_string();
        let file_id = file_id.to_string();

        self.pool.with_conn(|conn| {
            let row = files::table
                .filter(files::project_id.eq(project_id))
                .filter(files::id.eq(file_id))
                .select(FileRow::as_select())
                .first::<FileRow>(conn)
                .optional()?;

            row.map(FileRow::try_into_file).transpose()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::value_object::language::ELanguage;

    async fn test_repo() -> SqlProjectRepository {
        let pool = DbPool::connect("sqlite::memory:")
            .await
            .expect("sqlite memory connect");
        pool.migrate().await.expect("migrate");
        SqlProjectRepository::new(pool)
    }

    fn sample_project() -> SProject {
        let nested_id = Uuid::new_v4();
        let nested_file_id = Uuid::new_v4();
        let root_folder_id = Uuid::new_v4();
        let root_file_id = Uuid::new_v4();

        SProject {
            id: Uuid::new_v4(),
            session_id: Uuid::new_v4(),
            name: "demo".to_string(),
            language: ELanguage::PY,
            folders: vec![SFolder {
                id: root_folder_id,
                name: "src".to_string(),
                path: "src".to_string(),
                folder: vec![SFolder {
                    id: nested_id,
                    name: "lib".to_string(),
                    path: "src/lib".to_string(),
                    folder: vec![],
                    files: vec![SFile {
                        id: nested_file_id,
                        name: "util.py".to_string(),
                        size: 3,
                        content: "x=1".to_string(),
                        path: "src/lib/util.py".to_string(),
                    }],
                }],
                files: vec![SFile {
                    id: root_file_id,
                    name: "main.py".to_string(),
                    size: 12,
                    content: "print('hi')".to_string(),
                    path: "src/main.py".to_string(),
                }],
            }],
        }
    }

    #[tokio::test]
    async fn create_and_find_full_tree() {
        let repo = test_repo().await;
        let project = sample_project();

        repo.create(project.clone(), project.session_id, None)
            .await
            .unwrap();

        let loaded = repo
            .find_by_id(project.id)
            .await
            .unwrap()
            .expect("project should exist");

        assert_eq!(loaded.name, "demo");
        assert_eq!(loaded.folders.len(), 1);
        assert_eq!(loaded.folders[0].name, "src");
        assert_eq!(loaded.folders[0].files.len(), 1);
        assert_eq!(loaded.folders[0].files[0].content, "print('hi')");
        assert_eq!(loaded.folders[0].folder.len(), 1);
        assert_eq!(loaded.folders[0].folder[0].files[0].content, "x=1");
    }

    #[tokio::test]
    async fn granular_browse_and_get_file() {
        let repo = test_repo().await;
        let project = sample_project();
        let src_id = project.folders[0].id;
        let nested_id = project.folders[0].folder[0].id;
        let file_id = project.folders[0].folder[0].files[0].id;

        repo.create(project.clone(), project.session_id, Some(Uuid::new_v4()))
            .await
            .unwrap();

        let meta = repo
            .find_meta_by_id(project.id)
            .await
            .unwrap()
            .expect("meta");
        assert_eq!(meta.name, "demo");

        let root = repo.list_children(project.id, None).await.unwrap();
        assert_eq!(root.folders.len(), 1);
        assert!(root.files.is_empty());

        let src = repo.list_children(project.id, Some(src_id)).await.unwrap();
        assert_eq!(src.folders.len(), 1);
        assert_eq!(src.files.len(), 1);
        assert_eq!(src.files[0].name, "main.py");

        let nested = repo
            .list_children(project.id, Some(nested_id))
            .await
            .unwrap();
        assert_eq!(nested.files.len(), 1);
        assert_eq!(nested.files[0].id, file_id);

        let file = repo
            .get_file(project.id, file_id)
            .await
            .unwrap()
            .expect("file");
        assert_eq!(file.content, "x=1");
    }

    #[tokio::test]
    async fn update_replaces_tree() {
        let repo = test_repo().await;
        let mut project = sample_project();
        repo.create(project.clone(), project.session_id, None)
            .await
            .unwrap();

        project.name = "renamed".to_string();
        project.language = ELanguage::NODEJS;
        project.folders = vec![SFolder {
            id: Uuid::new_v4(),
            name: "app".to_string(),
            path: "app".to_string(),
            folder: vec![],
            files: vec![SFile {
                id: Uuid::new_v4(),
                name: "index.js".to_string(),
                size: 2,
                content: "{}".to_string(),
                path: "app/index.js".to_string(),
            }],
        }];

        repo.update(project.clone(), project.session_id, None)
            .await
            .unwrap();

        let loaded = repo.find_by_id(project.id).await.unwrap().unwrap();
        assert_eq!(loaded.name, "renamed");
        assert_eq!(loaded.language, ELanguage::NODEJS);
        assert_eq!(loaded.folders.len(), 1);
        assert_eq!(loaded.folders[0].name, "app");
        assert_eq!(loaded.folders[0].files[0].content, "{}");
    }

    #[tokio::test]
    async fn find_by_id_returns_none_when_missing() {
        let repo = test_repo().await;
        assert!(repo.find_by_id(Uuid::new_v4()).await.unwrap().is_none());
    }
}
