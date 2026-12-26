//! **bharat-base** — Access-style relational database core for **Bharat Office**.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldType {
    Text,
    Number,
    InrCurrency,
    Boolean,
    Date,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldDef {
    pub name: String,
    pub kind: FieldType,
    pub primary_key: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DbTable {
    pub name: String,
    pub fields: Vec<FieldDef>,
    pub rows: Vec<Vec<String>>,
}

impl DbTable {
    pub fn new(name: impl Into<String>, fields: Vec<FieldDef>) -> Self {
        Self { name: name.into(), fields, rows: Vec::new() }
    }

    pub fn insert_row(&mut self, row: Vec<String>) -> Result<(), String> {
        if row.len() != self.fields.len() {
            return Err(format!("expected {} columns, got {}", self.fields.len(), row.len()));
        }
        if let Some(pk_idx) = self.fields.iter().position(|f| f.primary_key) {
            let pk_val = &row[pk_idx];
            if self.rows.iter().any(|r| &r[pk_idx] == pk_val) {
                return Err(format!("duplicate primary key `{pk_val}`"));
            }
        }
        self.rows.push(row);
        Ok(())
    }

    pub fn filter_contains(&self, query: &str) -> Vec<&Vec<String>> {
        let q = query.trim().to_lowercase();
        self.rows
            .iter()
            .filter(|r| r.iter().any(|cell| cell.to_lowercase().contains(&q)))
            .collect()
    }

    pub fn to_csv(&self) -> String {
        let mut out = self.fields.iter().map(|f| f.name.clone()).collect::<Vec<_>>().join(",");
        out.push('\n');
        for r in &self.rows {
            out.push_str(&r.join(","));
            out.push('\n');
        }
        out
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Database {
    pub title: String,
    pub tables: Vec<DbTable>,
    pub queries: Vec<(String, String)>, // (name, SQL text)
    pub forms: Vec<String>,
    pub reports: Vec<String>,
}

impl Database {
    pub fn sample_gst_customers() -> Self {
        let mut tbl = DbTable::new(
            "Customers",
            vec![
                FieldDef { name: "ID".into(), kind: FieldType::Number, primary_key: true },
                FieldDef { name: "Company".into(), kind: FieldType::Text, primary_key: false },
                FieldDef { name: "GSTIN".into(), kind: FieldType::Text, primary_key: false },
            ],
        );
        let _ = tbl.insert_row(vec!["1".into(), "Bharat Tech Pvt Ltd".into(), "27ABCDE1234F1Z5".into()]);
        let _ = tbl.insert_row(vec!["2".into(), "Sahyadri Traders".into(), "29AABCS1429B1Z1".into()]);
        Self {
            title: "Bharat_Customers.bbase".into(),
            tables: vec![tbl],
            queries: vec![("All Customers".into(), "SELECT * FROM Customers;".into())],
            forms: vec!["Customer Entry Form".into()],
            reports: vec!["GST Directory Report".into()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_primary_key_and_filters() {
        let mut db = Database::sample_gst_customers();
        let t = &mut db.tables[0];
        assert!(t.insert_row(vec!["1".into(), "Dup".into(), "00".into()]).is_err());
        assert_eq!(t.filter_contains("sahyadri").len(), 1);
        assert!(t.to_csv().starts_with("ID,Company,GSTIN\n"));
    }
}
