use crate::knowledge::{
    provider::KnowledgeProvider, query::SearchQuery, result::SearchResult, source::KnowledgeSource,
};

pub struct NodeProvider;

impl KnowledgeProvider for NodeProvider {
    fn id(&self) -> &'static str {
        "node"
    }

    fn name(&self) -> &'static str {
        "This Macksie Node"
    }

    fn search(&self, query: &SearchQuery) -> Vec<SearchResult> {
        vec![SearchResult {
            title: format!("Results from this node for '{}'", query.text),
            location: "local://node".to_string(),
            summary: "Placeholder provider for future local knowledge.".to_string(),
            score: 1.0,
            source: KnowledgeSource::LocalFiles,
        }]
    }
}
