use crate::domains::finance::FinanceIndex;

pub enum DomainIndex {
    Finance(FinanceIndex),
}

impl DomainIndex {
    pub fn as_finance(&self) -> Option<&FinanceIndex> {
        match self {
            Self::Finance(index) => Some(index),
        }
    }
}
