#[derive(Debug, Clone)]
pub enum KnowledgeSource {
    Web,
    LocalFiles,
    Conversations,
    Email,
    Calendar,
    AI,
    TrustedNodes,
    PublicDomain,
}
