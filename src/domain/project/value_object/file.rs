#[derive(Debug, Clone)]
pub struct SFile {
    pub id: uuid::Uuid,
    pub name: String,
    pub size: u32,
    pub content: String,
    pub path: String,
}
