pub mod database;
pub mod dispatch;

use dispatch::DomainIndex;

pub struct EngineState {
    pub domains: Vec<DomainIndex>,
}

impl EngineState {
    pub fn finance(&self) -> Option<&crate::domains::finance::FinanceIndex> {
        self.domains.iter().find_map(DomainIndex::as_finance)
    }
}
