use super::source::KnowledgeSource;

#[derive(Debug, Clone)]
pub struct SearchResult {
    pub title: String,
    pub location: String,
    pub summary: String,
    pub score: f32,
    pub source: KnowledgeSource,
}
