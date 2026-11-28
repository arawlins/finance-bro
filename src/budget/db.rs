use crate::budget::ledger::{BudgetStore, Transaction};
use crate::budget::rules::BudgetRules;
use rusqlite::{params, Connection};
use std::collections::{BTreeMap, HashMap};

pub struct BudgetDb {
    conn: Connection,
}

pub type TxIdentityKey = (String, String, i64, String, String);

#[derive(Debug, Clone)]
pub struct MonthSummary {
    pub has_bank: bool,
    pub bank_inflow: f64,
    pub bank_outflow: f64,
    pub expenses: f64,
    pub expense_categories: BTreeMap<String, f64>,
}

#[derive(Debug, Clone)]
pub struct BudgetSummaryMetrics {
    pub has_bank_data: bool,
    pub bank_inflow: f64,
    pub bank_outflow: f64,
    pub total_expenses: f64,
    pub expense_categories: BTreeMap<String, f64>,
    pub monthly_aggregates: BTreeMap<String, MonthSummary>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
}

impl BudgetDb {
    /// Initialize in-memory SQLite instance with transactions and rules schema
    pub fn new() -> Result<Self, rusqlite::Error> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(
            "CREATE TABLE transactions (
                id TEXT PRIMARY KEY,
                type TEXT NOT NULL,
                amount REAL NOT NULL,
                category TEXT NOT NULL,
                description TEXT NOT NULL,
                date TEXT NOT NULL,
                account TEXT NOT NULL,
                sort_order INTEGER NOT NULL
            );
            CREATE INDEX idx_tx_date ON transactions(date);
            CREATE INDEX idx_tx_type ON transactions(type);
            CREATE INDEX idx_tx_category ON transactions(category);
            CREATE INDEX idx_tx_account ON transactions(account);

            CREATE TABLE category_rules (
                keyword TEXT PRIMARY KEY,
                category TEXT NOT NULL
            );",
        )?;
        Ok(Self { conn })
    }

    /// Helper to initialize and load both budget and rules in one call
    pub fn open_or_load(
        budget_store: &BudgetStore,
        rules_store: &BudgetRules,
    ) -> Result<Self, rusqlite::Error> {
        let mut db = Self::new()?;
        db.load_budget(budget_store)?;
        db.load_rules(rules_store)?;
        Ok(db)
    }

    /// Load budget store transactions into SQLite table
    pub fn load_budget(&mut self, store: &BudgetStore) -> Result<(), rusqlite::Error> {
        self.conn.execute("DELETE FROM transactions", [])?;
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO transactions (id, type, amount, category, description, date, account, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for (i, t) in store.transactions.iter().enumerate() {
                stmt.execute(params![
                    t.id,
                    t.r#type.as_str(),
                    t.amount,
                    t.category,
                    t.description,
                    t.date,
                    t.account.as_str(),
                    i as i64
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Dump SQLite transactions table back into a BudgetStore
    pub fn dump_budget(&self) -> Result<BudgetStore, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT id, type, amount, category, description, date, account
             FROM transactions
             ORDER BY sort_order ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let type_str: String = row.get(1)?;
            let r_type = type_str.parse().map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    1,
                    rusqlite::types::Type::Text,
                    Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
                )
            })?;
            let account_str: String = row.get(6)?;
            let account = account_str.parse().map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    6,
                    rusqlite::types::Type::Text,
                    Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
                )
            })?;
            Ok(Transaction {
                id: row.get(0)?,
                r#type: r_type,
                amount: row.get(2)?,
                category: row.get(3)?,
                description: row.get(4)?,
                date: row.get(5)?,
                account,
            })
        })?;
        let mut transactions = Vec::new();
        for r in rows {
            transactions.push(r?);
        }
        Ok(BudgetStore { transactions })
    }

    /// Load category rules into SQLite table
    pub fn load_rules(&mut self, rules: &BudgetRules) -> Result<(), rusqlite::Error> {
        self.conn.execute("DELETE FROM category_rules", [])?;
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO category_rules (keyword, category)
                 VALUES (?1, ?2)",
            )?;
            for (kw, cat) in &rules.category_rules {
                stmt.execute(params![kw, cat])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Dump SQLite category rules table back into a BudgetRules
    pub fn dump_rules(&self) -> Result<BudgetRules, rusqlite::Error> {
        let mut stmt = self
            .conn
            .prepare("SELECT keyword, category FROM category_rules ORDER BY keyword ASC")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut category_rules = BTreeMap::new();
        for r in rows {
            let (k, v) = r?;
            category_rules.insert(k, v);
        }
        Ok(BudgetRules { category_rules })
    }

    /// Add a single transaction prepended to the store (sort_order 0)
    pub fn add_transaction(&mut self, t: &Transaction) -> Result<(), rusqlite::Error> {
        self.conn
            .execute("UPDATE transactions SET sort_order = sort_order + 1", [])?;
        self.conn.execute(
            "INSERT INTO transactions (id, type, amount, category, description, date, account, sort_order)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0)",
            params![
                t.id,
                t.r#type.as_str(),
                t.amount,
                t.category,
                t.description,
                t.date,
                t.account.as_str()
            ],
        )?;
        Ok(())
    }

    /// Add a batch of transactions prepended to the store in order
    pub fn add_transactions_prepended(
        &mut self,
        txs: &[Transaction],
    ) -> Result<(), rusqlite::Error> {
        if txs.is_empty() {
            return Ok(());
        }
        let n = txs.len() as i64;
        self.conn.execute(
            &format!("UPDATE transactions SET sort_order = sort_order + {}", n),
            [],
        )?;
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO transactions (id, type, amount, category, description, date, account, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for (i, t) in txs.iter().enumerate() {
                stmt.execute(params![
                    t.id,
                    t.r#type.as_str(),
                    t.amount,
                    t.category,
                    t.description,
                    t.date,
                    t.account.as_str(),
                    i as i64
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Filter transactions with SQL
    pub fn list_transactions(
        &self,
        tx_type: Option<&str>,
        category: Option<&str>,
        account: Option<&str>,
        limit: Option<usize>,
    ) -> Result<Vec<Transaction>, rusqlite::Error> {
        let mut sql = String::from(
            "SELECT id, type, amount, category, description, date, account
             FROM transactions
             WHERE NOT (type = 'income' AND LOWER(category) = 'credit card payment')",
        );
        let mut params_vec: Vec<rusqlite::types::Value> = Vec::new();

        if let Some(ty) = tx_type {
            sql.push_str(" AND LOWER(type) = LOWER(?)");
            params_vec.push(ty.to_string().into());
        }
        if let Some(cat) = category {
            sql.push_str(" AND LOWER(category) LIKE '%' || LOWER(?) || '%'");
            params_vec.push(cat.to_string().into());
        }
        if let Some(acc) = account {
            sql.push_str(" AND LOWER(account) = LOWER(?)");
            params_vec.push(acc.to_string().into());
        }
        sql.push_str(" ORDER BY sort_order ASC");
        if let Some(lim) = limit {
            sql.push_str(" LIMIT ?");
            params_vec.push((lim as i64).into());
        }

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(params_vec), |row| {
            let type_str: String = row.get(1)?;
            let r_type = type_str.parse().map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    1,
                    rusqlite::types::Type::Text,
                    Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
                )
            })?;
            let account_str: String = row.get(6)?;
            let account = account_str.parse().map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    6,
                    rusqlite::types::Type::Text,
                    Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
                )
            })?;
            Ok(Transaction {
                id: row.get(0)?,
                r#type: r_type,
                amount: row.get(2)?,
                category: row.get(3)?,
                description: row.get(4)?,
                date: row.get(5)?,
                account,
            })
        })?;
        let mut res = Vec::new();
        for r in rows {
            res.push(r?);
        }
        Ok(res)
    }

    /// Compute summary metrics for cash flow, expense categories, date range, and monthly aggregates
    pub fn compute_summary_metrics(&self) -> Result<BudgetSummaryMetrics, rusqlite::Error> {
        let has_bank_data: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM transactions WHERE account = 'bank')",
            [],
            |r| r.get(0),
        )?;

        let (min_date, max_date): (Option<String>, Option<String>) = self.conn.query_row(
            "SELECT MIN(date), MAX(date)
             FROM transactions
             WHERE NOT (type = 'income' AND LOWER(category) = 'credit card payment')",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;

        // Query all relevant rows ordered by date for monthly and category aggregation
        let mut stmt = self.conn.prepare(
            "SELECT id, type, amount, category, date, account
             FROM transactions
             WHERE NOT (type = 'income' AND LOWER(category) = 'credit card payment')
             ORDER BY date ASC",
        )?;

        let mut bank_inflow = 0.0;
        let mut bank_outflow = 0.0;
        let mut total_expenses = 0.0;
        let mut expense_categories = BTreeMap::new();
        let mut monthly_aggregates: BTreeMap<String, MonthSummary> = BTreeMap::new();

        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(1)?, // type
                row.get::<_, f64>(2)?,    // amount
                row.get::<_, String>(3)?, // category
                row.get::<_, String>(4)?, // date
                row.get::<_, String>(5)?, // account
            ))
        })?;

        for r in rows {
            let (r_type, amount, category, date, account) = r?;
            let month = if date.len() >= 7 {
                date[0..7].to_string()
            } else {
                "Unknown".to_string()
            };
            let month_entry = monthly_aggregates
                .entry(month)
                .or_insert_with(|| MonthSummary {
                    has_bank: false,
                    bank_inflow: 0.0,
                    bank_outflow: 0.0,
                    expenses: 0.0,
                    expense_categories: BTreeMap::new(),
                });

            if account == "bank" {
                month_entry.has_bank = true;
                if r_type == "income" {
                    bank_inflow += amount;
                    month_entry.bank_inflow += amount;
                } else if r_type == "return" || category.eq_ignore_ascii_case("return") {
                    bank_outflow -= amount;
                    month_entry.bank_outflow -= amount;
                    total_expenses -= amount;
                    *expense_categories
                        .entry("Return".to_string())
                        .or_insert(0.0) -= amount;
                    month_entry.expenses -= amount;
                    *month_entry
                        .expense_categories
                        .entry("Return".to_string())
                        .or_insert(0.0) -= amount;
                } else {
                    bank_outflow += amount;
                    month_entry.bank_outflow += amount;
                    if !category.eq_ignore_ascii_case("Credit Card Payment") {
                        total_expenses += amount;
                        *expense_categories.entry(category.clone()).or_insert(0.0) += amount;
                        month_entry.expenses += amount;
                        *month_entry
                            .expense_categories
                            .entry(category.clone())
                            .or_insert(0.0) += amount;
                    }
                }
            } else {
                // Credit Card
                if r_type == "return" || category.eq_ignore_ascii_case("return") {
                    total_expenses -= amount;
                    *expense_categories
                        .entry("Return".to_string())
                        .or_insert(0.0) -= amount;
                    month_entry.expenses -= amount;
                    *month_entry
                        .expense_categories
                        .entry("Return".to_string())
                        .or_insert(0.0) -= amount;
                } else if r_type == "expense"
                    && !category.eq_ignore_ascii_case("Credit Card Payment")
                {
                    total_expenses += amount;
                    *expense_categories.entry(category.clone()).or_insert(0.0) += amount;
                    month_entry.expenses += amount;
                    *month_entry
                        .expense_categories
                        .entry(category.clone())
                        .or_insert(0.0) += amount;
                }
            }
        }

        Ok(BudgetSummaryMetrics {
            has_bank_data,
            bank_inflow,
            bank_outflow,
            total_expenses,
            expense_categories,
            monthly_aggregates,
            start_date: min_date,
            end_date: max_date,
        })
    }

    /// Calculate average monthly savings from bank transactions using SQLite CTE
    pub fn get_average_monthly_savings(&self) -> Result<Option<f64>, rusqlite::Error> {
        let has_bank: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM transactions WHERE account = 'bank')",
            [],
            |r| r.get(0),
        )?;
        if !has_bank {
            return Ok(None);
        }

        let mut stmt = self.conn.prepare(
            "SELECT type, amount, category, date
             FROM transactions
             WHERE account = 'bank'
               AND NOT (type = 'income' AND LOWER(category) = 'credit card payment')",
        )?;

        let mut monthly_flows: BTreeMap<String, (f64, f64)> = BTreeMap::new();
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, f64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;

        for r in rows {
            let (r_type, amount, category, date) = r?;
            let month = if date.len() >= 7 {
                date[0..7].to_string()
            } else {
                "Unknown".to_string()
            };
            let entry = monthly_flows.entry(month).or_insert((0.0, 0.0));
            if r_type == "income" {
                entry.0 += amount;
            } else if r_type == "return" || category.eq_ignore_ascii_case("return") {
                entry.1 -= amount;
            } else {
                entry.1 += amount;
            }
        }

        if monthly_flows.is_empty() {
            return Ok(None);
        }

        let total_net: f64 = monthly_flows.values().map(|(inf, outf)| inf - outf).sum();
        let avg = total_net / (monthly_flows.len() as f64);
        Ok(Some(avg))
    }

    /// Calculate estimated annual gross income from salary/payroll transactions
    pub fn get_estimated_annual_income(&self) -> Result<Option<f64>, rusqlite::Error> {
        let has_explicit_salary: bool = self.conn.query_row(
            "SELECT EXISTS(
                SELECT 1 FROM transactions
                WHERE type = 'income'
                  AND (LOWER(category) LIKE '%salary%' OR LOWER(category) LIKE '%payroll%' OR LOWER(category) LIKE '%wage%')
            )",
            [],
            |r| r.get(0),
        )?;

        let mut stmt = self.conn.prepare(
            "SELECT amount, category, date
             FROM transactions
             WHERE type = 'income'
               AND LOWER(category) NOT IN ('credit card payment', 'transfer', 'return', 'reimbursement')",
        )?;

        let mut monthly_income: BTreeMap<String, f64> = BTreeMap::new();
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, f64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;

        for r in rows {
            let (amount, category, date) = r?;
            let cat = category.to_lowercase();
            let is_earned = cat.contains("salary")
                || cat.contains("income")
                || cat.contains("payroll")
                || cat.contains("wage");

            if has_explicit_salary && !is_earned {
                continue;
            }

            let month = if date.len() >= 7 {
                date[0..7].to_string()
            } else {
                "Unknown".to_string()
            };
            *monthly_income.entry(month).or_insert(0.0) += amount;
        }

        if monthly_income.is_empty() {
            return Ok(None);
        }

        let total: f64 = monthly_income.values().sum();
        let num_months = monthly_income.len() as f64;
        let avg_monthly = total / num_months;
        Ok(Some(avg_monthly * 12.0))
    }

    /// Get existing transaction multiset counts for fast deduplication during file import
    pub fn get_multiset_counts(&self) -> Result<HashMap<TxIdentityKey, usize>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT date, type, CAST(ROUND(amount * 100.0) AS INTEGER), description, account
             FROM transactions",
        )?;
        let mut counts = HashMap::new();
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;
        for r in rows {
            *counts.entry(r?).or_insert(0) += 1;
        }
        Ok(counts)
    }

    /// Match a merchant description against category rules using SQL substring match (longest keyword wins)
    #[allow(dead_code)]
    pub fn match_category_rule(
        &self,
        description: &str,
    ) -> Result<Option<String>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT category
             FROM category_rules
             WHERE instr(UPPER(?1), UPPER(keyword)) > 0
             ORDER BY length(keyword) DESC
             LIMIT 1",
        )?;
        let mut rows = stmt.query(params![description])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row.get(0)?))
        } else {
            Ok(None)
        }
    }

    /// Add a rule into the category_rules table
    pub fn add_category_rule(
        &mut self,
        keyword: &str,
        category: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT OR REPLACE INTO category_rules (keyword, category) VALUES (?1, ?2)",
            params![keyword, category],
        )?;
        Ok(())
    }

    /// Remove a rule from the category_rules table
    pub fn remove_category_rule(&mut self, keyword: &str) -> Result<bool, rusqlite::Error> {
        let rows_affected = self.conn.execute(
            "DELETE FROM category_rules WHERE keyword = ?1",
            params![keyword],
        )?;
        Ok(rows_affected > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::budget::{AccountType, TransactionType};

    #[test]
    fn test_budget_db_lifecycle() {
        let mut db = BudgetDb::new().expect("Failed to initialize BudgetDb");

        let tx1 = Transaction {
            id: "tx1".to_string(),
            r#type: TransactionType::Income,
            amount: 5000.0,
            category: "Salary".to_string(),
            description: "Paycheck".to_string(),
            date: "2026-03-01".to_string(),
            account: AccountType::Bank,
        };
        let tx2 = Transaction {
            id: "tx2".to_string(),
            r#type: TransactionType::Expense,
            amount: 1500.0,
            category: "Rent".to_string(),
            description: "Apartment".to_string(),
            date: "2026-03-05".to_string(),
            account: AccountType::Bank,
        };

        db.add_transaction(&tx1).unwrap();
        db.add_transaction(&tx2).unwrap();

        let list = db.list_transactions(None, None, None, None).unwrap();
        assert_eq!(list.len(), 2);
        // tx2 was added last, so it has sort_order 0 (newest first)
        assert_eq!(list[0].id, "tx2");
        assert_eq!(list[1].id, "tx1");

        let metrics = db.compute_summary_metrics().unwrap();
        assert_eq!(metrics.bank_inflow, 5000.0);
        assert_eq!(metrics.bank_outflow, 1500.0);
        assert_eq!(metrics.total_expenses, 1500.0);
        assert_eq!(metrics.start_date.as_deref(), Some("2026-03-01"));
        assert_eq!(metrics.end_date.as_deref(), Some("2026-03-05"));

        let savings = db.get_average_monthly_savings().unwrap();
        assert_eq!(savings, Some(3500.0));
    }

    #[test]
    fn test_rules_db_matching() {
        let mut db = BudgetDb::new().unwrap();
        db.add_category_rule("UBER", "Transportation").unwrap();
        db.add_category_rule("UBER EATS", "Dining").unwrap();

        // Longest keyword wins
        let matched1 = db.match_category_rule("UBER *TRIP 123").unwrap();
        assert_eq!(matched1.as_deref(), Some("Transportation"));

        let matched2 = db.match_category_rule("UBER EATS PENDING").unwrap();
        assert_eq!(matched2.as_deref(), Some("Dining"));

        let removed = db.remove_category_rule("UBER").unwrap();
        assert!(removed);
        let matched3 = db.match_category_rule("UBER *TRIP 123").unwrap();
        assert_eq!(matched3, None);
    }
}
