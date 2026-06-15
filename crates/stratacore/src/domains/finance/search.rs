use tantivy::{
    schema::{Field, Schema, STORED, STRING, TEXT},
    Index,
};

#[derive(Clone)]
pub struct FinanceSearch {
    pub index: Index,
    pub id: Field,
    pub description: Field,
    pub risk_factors: Field,
}

impl FinanceSearch {
    pub fn in_memory() -> anyhow::Result<Self> {
        let mut schema_builder = Schema::builder();
        let id = schema_builder.add_text_field("id", STRING | STORED);
        let description = schema_builder.add_text_field("description", TEXT);
        let risk_factors = schema_builder.add_text_field("risk_factors", TEXT);
        let schema = schema_builder.build();
        let index = Index::create_in_ram(schema);

        Ok(Self {
            index,
            id,
            description,
            risk_factors,
        })
    }
}
