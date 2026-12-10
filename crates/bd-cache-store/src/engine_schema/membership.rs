//! Engine-keyed table membership for paired stores.
//!
//! [`EngineStore`](crate::engine_schema::EngineStore) does not read this module. A project
//! whose engines share one schema uses [`Membership::empty`] and can delete
//! `membership.toml` plus this module. The adaptor in sprint b-7 is the first
//! runtime consumer (ADR-RUN-0305 point 5). Until then the `toml` crate
//! parses the file only in tests, so a generated project does not take a
//! runtime parser dependency.

use std::borrow::Borrow;
use std::collections::BTreeMap;

use super::{TableName, require_identifier};

/// Failure in a paired-store membership description.
#[derive(Debug, PartialEq, Eq)]
pub struct MembershipError {
    message: String,
}

impl std::fmt::Display for MembershipError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for MembershipError {}

impl MembershipError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Engine key in a membership description (`sqlite`, `postgres`, or `mysql`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EngineName(String);

impl EngineName {
    /// Wraps `name` when it is one engine identifier.
    ///
    /// # Errors
    ///
    /// Returns [`MembershipError`] when `name` is empty or contains `.`.
    pub fn new(name: impl AsRef<str>) -> Result<Self, MembershipError> {
        let name = name.as_ref();
        require_identifier(name).map_err(|_| {
            MembershipError::new(format!("engine name {name:?} is empty or dotted"))
        })?;
        Ok(Self(name.to_owned()))
    }

    /// Engine name text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for EngineName {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl std::fmt::Display for EngineName {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// One column stored on a single engine, written `table.column`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnRef {
    table: TableName,
    column: String,
}

impl ColumnRef {
    /// Parses `table.column`.
    ///
    /// # Errors
    ///
    /// Returns [`MembershipError`] when `text` is not one table identifier, a
    /// dot, and one column identifier.
    pub fn parse(text: &str) -> Result<Self, MembershipError> {
        let Some((table, column)) = text.split_once('.') else {
            return Err(MembershipError::new(format!(
                "column {text} is not table.column"
            )));
        };
        let table = TableName::new(table)
            .map_err(|_| MembershipError::new(format!("column {text} is not table.column")))?;
        require_identifier(column)
            .map_err(|_| MembershipError::new(format!("column {text} is not table.column")))?;
        Ok(Self {
            table,
            column: column.to_owned(),
        })
    }

    /// Table that owns the column.
    #[must_use]
    pub fn table(&self) -> &TableName {
        &self.table
    }

    /// Column identifier.
    #[must_use]
    pub fn column(&self) -> &str {
        &self.column
    }
}

impl std::fmt::Display for ColumnRef {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}.{}", self.table, self.column)
    }
}

/// Tables and columns that exist on one named engine and not on every engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineMembership {
    tables: Vec<TableName>,
    columns: Vec<ColumnRef>,
}

impl EngineMembership {
    /// Builds one engine's one-sided names.
    ///
    /// # Errors
    ///
    /// Returns [`MembershipError`] when a table name is empty or dotted, a
    /// table is repeated, or a column is not `table.column`.
    pub fn try_new(tables: Vec<String>, columns: Vec<String>) -> Result<Self, MembershipError> {
        Ok(Self {
            tables: unique_tables("tables", tables)?,
            columns: columns
                .iter()
                .map(|column| ColumnRef::parse(column))
                .collect::<Result<Vec<_>, _>>()?,
        })
    }

    /// Tables stored on this engine and not listed as shared.
    #[must_use]
    pub fn tables(&self) -> &[TableName] {
        &self.tables
    }

    /// Columns stored on this engine only, written as `table.column`.
    #[must_use]
    pub fn columns(&self) -> &[ColumnRef] {
        &self.columns
    }
}

/// Tables shared by every engine, plus tables and columns that exist on only
/// some engines.
///
/// Keys of [`Membership::only_in`] are engine names (`sqlite`, `postgres`,
/// `mysql`), not a fixed sqlite/remote pair. An empty description is valid
/// when every engine stores the same tables and columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Membership {
    shared: Vec<TableName>,
    only_in: BTreeMap<EngineName, EngineMembership>,
}

impl Membership {
    /// A description with no shared tables and no one-sided names.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            shared: Vec::new(),
            only_in: BTreeMap::new(),
        }
    }

    /// Builds a description from already-split names.
    ///
    /// # Errors
    ///
    /// Returns [`MembershipError`] when a name is empty or dotted, a table is
    /// both shared and one-sided, or a column is not `table.column` on a
    /// table that engine stores.
    pub fn try_new(
        shared: Vec<String>,
        only_in: BTreeMap<String, EngineMembership>,
    ) -> Result<Self, MembershipError> {
        let shared = unique_tables("shared", shared)?;
        let mut sides = BTreeMap::new();
        for (engine, side) in only_in {
            let engine = EngineName::new(engine)?;
            sides.insert(engine, side);
        }
        let membership = Self {
            shared,
            only_in: sides,
        };
        membership.check_relations()?;
        Ok(membership)
    }

    /// Tables that exist on every engine.
    #[must_use]
    pub fn shared(&self) -> &[TableName] {
        &self.shared
    }

    /// One-sided tables and columns, keyed by engine name.
    #[must_use]
    pub fn only_in(&self) -> &BTreeMap<EngineName, EngineMembership> {
        &self.only_in
    }

    /// Engine names that declare a one-sided table or column.
    pub fn engines(&self) -> impl Iterator<Item = &str> {
        self.only_in.keys().map(EngineName::as_str)
    }

    fn check_relations(&self) -> Result<(), MembershipError> {
        for (engine, side) in &self.only_in {
            for table in side.tables() {
                if self.shared.iter().any(|name| name == table) {
                    return Err(MembershipError::new(format!(
                        "table {table} is shared and listed under {engine}"
                    )));
                }
            }
            for column in side.columns() {
                let on_engine = self.shared.iter().any(|name| name == column.table())
                    || side.tables().iter().any(|name| name == column.table());
                if !on_engine {
                    return Err(MembershipError::new(format!(
                        "column {column} names a table {engine} does not store"
                    )));
                }
            }
        }
        Ok(())
    }
}

fn unique_tables(label: &str, names: Vec<String>) -> Result<Vec<TableName>, MembershipError> {
    let mut tables = Vec::with_capacity(names.len());
    for name in names {
        let table = TableName::new(&name).map_err(|_| {
            MembershipError::new(format!("{label} contains an empty or dotted name"))
        })?;
        if tables.iter().any(|existing| existing == &table) {
            return Err(MembershipError::new(format!(
                "{label} lists {name} more than once"
            )));
        }
        tables.push(table);
    }
    Ok(tables)
}
