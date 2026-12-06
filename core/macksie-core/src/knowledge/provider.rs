use super::{query::SearchQuery, result::SearchResult};

pub trait KnowledgeProvider: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn search(&self, query: &SearchQuery) -> Vec<SearchResult>;
}
