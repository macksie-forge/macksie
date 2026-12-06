use std::sync::Arc;

use super::provider::KnowledgeProvider;

pub struct KnowledgeRegistry {
    providers: Vec<Arc<dyn KnowledgeProvider>>,
}

impl KnowledgeRegistry {
    pub fn new() -> Self {
        Self {
            providers: Vec::new(),
        }
    }

    pub fn register<P>(&mut self, provider: P)
    where
        P: KnowledgeProvider + 'static,
    {
        self.providers.push(Arc::new(provider));
    }

    pub fn provider_count(&self) -> usize {
        self.providers.len()
    }

    pub fn provider_names(&self) -> Vec<&'static str> {
        self.providers.iter().map(|p| p.name()).collect()
    }
}
