#[derive(Debug, Default)]
pub struct KnowledgeEngine;

impl KnowledgeEngine {
    pub fn new() -> Self {
        Self
    }

    pub fn name(&self) -> &'static str {
        "Macksie Knowledge Engine"
    }
}
