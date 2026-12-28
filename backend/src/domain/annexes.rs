//! Annexes comptables lÃ©gales I / II / III du dÃ©cret du 14 mars 2005
//! (LEGAL.md Â§4.2 â EP-004-S13). Assemblage pur : tout montant calculable est
//! dÃ©rivÃ© cÃ´tÃ© serveur, les valeurs hors pÃ©rimÃ¨tre applicatif (soldes
//! bancaires, dettes fournisseurs, dÃ©penses du fonds travaux) sont saisies par
//! le syndic et persistÃ©es dans `annex_manual_value`.

use serde::Serialize;
use sqlx::types::Decimal;
use std::collections::BTreeMap;

use crate::db::annexes::{UnitReceivable, WorksFundTotals};
use crate::db::budget::BudgetLineRow;
use crate::errors::AppError;

/// Valeurs manuelles d'une annexe : ce que l'Application ne peut pas dÃ©river.
/// La liste est contrainte cÃ´tÃ© domaine, pas cÃ´tÃ© SQL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AnnexManualKey {
    BankBalanceCurrent,
    BankBalanceWorksFund,
    SupplierDebts,
    WorksFundSpent,
}

impl AnnexManualKey {
    pub const ALL: &'static [AnnexManualKey] = &[
        AnnexManualKey::BankBalanceCurrent,
        AnnexManualKey::BankBalanceWorksFund,
        AnnexManualKey::SupplierDebts,
        AnnexManualKey::WorksFundSpent,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            AnnexManualKey::BankBalanceCurrent => "bank_balance_current",
            AnnexManualKey::BankBalanceWorksFund => "bank_balance_works_fund",
            AnnexManualKey::SupplierDebts => "supplier_debts",
            AnnexManualKey::WorksFundSpent => "works_fund_spent",
        }
    }

    /// Un solde bancaire peut Ãªtre nÃ©gatif (dÃ©couvert) ; les dettes et les
    /// dÃ©penses ne le peuvent pas (contrÃ´lÃ© cÃ´tÃ© API avant upsert).
    pub fn allows_negative(self) -> bool {
        matches!(
            self,
            AnnexManualKey::BankBalanceCurrent | AnnexManualKey::BankBalanceWorksFund
        )
    }

    pub fn parse(key: &str) -> Result<Self, AppError> {
        Self::ALL
            .iter()
            .copied()
            .find(|candidate| candidate.as_str() == key)
            .ok_or_else(|| AppError::validation_code("errors.annexes.unknown_key"))
    }
}

/// ClÃ© â montant saisi pour un budget.
pub type AnnexManualValues = BTreeMap<AnnexManualKey, Decimal>;

/// Annexe I â Ãtat financier : crÃ©ances copropriÃ©taires, situation du fonds
/// travaux, soldes bancaires et dettes fournisseurs.
#[derive(Debug, Serialize)]
pub struct AnnexI {
    pub fiscal_year: i32,
    pub generated_at: chrono::DateTime<chrono::Utc>,
    pub receivables: Vec<UnitReceivable>,
    pub receivables_total: Decimal,
    pub works_fund_called: Decimal,
    pub works_fund_collected: Decimal,
    pub bank_balance_current: Option<Decimal>,
    pub bank_balance_works_fund: Option<Decimal>,
    pub supplier_debts: Option<Decimal>,
    pub manual_values_missing: Vec<AnnexManualKey>,
}

/// Une ligne de l'annexe II : groupement des lignes budgÃ©taires actives par
/// code comptable (`account_code = null` â rubrique Â« non codÃ© Â», jamais
/// silencieusement perdue).
#[derive(Debug, Serialize)]
pub struct AnnexIIRow {
    pub account_code: Option<String>,
    pub budgeted: Decimal,
    pub actual: Decimal,
    pub variance: Decimal,
}

/// Annexe II â Compte de gestion gÃ©nÃ©ral : budgÃ©tÃ© vs rÃ©alisÃ© par code
/// comptable, avec totaux.
#[derive(Debug, Serialize)]
pub struct AnnexII {
    pub fiscal_year: i32,
    pub generated_at: chrono::DateTime<chrono::Utc>,
    pub rows: Vec<AnnexIIRow>,
    pub total_budgeted: Decimal,
    pub total_actual: Decimal,
    pub total_variance: Decimal,
}

/// Annexe III â Compte de gestion du fonds travaux.
#[derive(Debug, Serialize)]
pub struct AnnexIII {
    pub fiscal_year: i32,
    pub generated_at: chrono::DateTime<chrono::Utc>,
    pub called: Decimal,
    pub collected: Decimal,
    pub spent: Option<Decimal>,
    pub balance: Option<Decimal>,
    pub manual_values_missing: Vec<AnnexManualKey>,
}

/// Les trois annexes servies en un seul appel.
#[derive(Debug, Serialize)]
pub struct Annexes {
    pub annex_i: AnnexI,
    pub annex_ii: AnnexII,
    pub annex_iii: AnnexIII,
}

fn manual_value(manual: &AnnexManualValues, key: AnnexManualKey) -> Option<Decimal> {
    manual.get(&key).copied()
}

/// ClÃ©s attendues absentes : la lacune est signalÃ©e, jamais muette.
fn missing_keys(manual: &AnnexManualValues, keys: &[AnnexManualKey]) -> Vec<AnnexManualKey> {
    keys.iter()
        .copied()
        .filter(|key| !manual.contains_key(key))
        .collect()
}

pub fn build_annex_i(
    fiscal_year: i32,
    receivables: Vec<UnitReceivable>,
    works_fund: &WorksFundTotals,
    manual: &AnnexManualValues,
) -> AnnexI {
    AnnexI {
        fiscal_year,
        generated_at: chrono::Utc::now(),
        receivables_total: receivables
            .iter()
            .fold(Decimal::ZERO, |sum, r| sum + r.amount),
        works_fund_called: works_fund.called,
        works_fund_collected: works_fund.collected,
        bank_balance_current: manual_value(manual, AnnexManualKey::BankBalanceCurrent),
        bank_balance_works_fund: manual_value(manual, AnnexManualKey::BankBalanceWorksFund),
        supplier_debts: manual_value(manual, AnnexManualKey::SupplierDebts),
        manual_values_missing: missing_keys(
            manual,
            &[
                AnnexManualKey::BankBalanceCurrent,
                AnnexManualKey::BankBalanceWorksFund,
                AnnexManualKey::SupplierDebts,
            ],
        ),
        receivables,
    }
}

pub fn build_annex_ii(fiscal_year: i32, lines: &[BudgetLineRow]) -> AnnexII {
    let mut rows: BTreeMap<Option<String>, AnnexIIRow> = BTreeMap::new();
    for line in lines {
        let row = rows.entry(line.account_code.clone()).or_insert(AnnexIIRow {
            account_code: line.account_code.clone(),
            budgeted: Decimal::ZERO,
            actual: Decimal::ZERO,
            variance: Decimal::ZERO,
        });
        row.budgeted += line.budgeted_amount;
        row.actual += line.actual_amount.unwrap_or(Decimal::ZERO);
    }
    let rows: Vec<AnnexIIRow> = rows
        .into_values()
        .map(|mut row| {
            row.variance = row.actual - row.budgeted;
            row
        })
        .collect();
    let total_budgeted = rows.iter().fold(Decimal::ZERO, |sum, r| sum + r.budgeted);
    let total_actual = rows.iter().fold(Decimal::ZERO, |sum, r| sum + r.actual);
    AnnexII {
        fiscal_year,
        generated_at: chrono::Utc::now(),
        total_variance: total_actual - total_budgeted,
        rows,
        total_budgeted,
        total_actual,
    }
}

pub fn build_annex_iii(
    fiscal_year: i32,
    works_fund: &WorksFundTotals,
    manual: &AnnexManualValues,
) -> AnnexIII {
    let spent = manual_value(manual, AnnexManualKey::WorksFundSpent);
    AnnexIII {
        fiscal_year,
        generated_at: chrono::Utc::now(),
        called: works_fund.called,
        collected: works_fund.collected,
        balance: spent.map(|spent| works_fund.collected - spent),
        spent,
        manual_values_missing: missing_keys(manual, &[AnnexManualKey::WorksFundSpent]),
    }
}

pub fn build_annexes(
    fiscal_year: i32,
    lines: &[BudgetLineRow],
    receivables: Vec<UnitReceivable>,
    works_fund: &WorksFundTotals,
    manual: &AnnexManualValues,
) -> Annexes {
    Annexes {
        annex_i: build_annex_i(fiscal_year, receivables, works_fund, manual),
        annex_ii: build_annex_ii(fiscal_year, lines),
        annex_iii: build_annex_iii(fiscal_year, works_fund, manual),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use uuid::Uuid;

    fn line(account_code: Option<&str>, budgeted: i64, actual: Option<i64>) -> BudgetLineRow {
        BudgetLineRow {
            id: Uuid::new_v4(),
            budget_id: Uuid::new_v4(),
            label: "Ligne".into(),
            key_id: Uuid::new_v4(),
            budgeted_amount: Decimal::new(budgeted, 0),
            actual_amount: actual.map(|v| Decimal::new(v, 0)),
            account_code: account_code.map(str::to_string),
            valid_from: NaiveDate::from_ymd_opt(2026, 1, 1).expect("date"),
            valid_to: None,
            rectificatif_version: None,
            version: 1,
        }
    }

    fn works_fund(called: i64, collected: i64) -> WorksFundTotals {
        WorksFundTotals {
            called: Decimal::new(called, 0),
            collected: Decimal::new(collected, 0),
        }
    }

    #[test]
    fn annex_ii_groups_by_code_and_keeps_the_uncoded_bucket() {
        let lines = vec![
            line(Some("602"), 1000, Some(800)),
            line(Some("602"), 500, None),
            line(None, 250, Some(250)),
        ];
        let annex = build_annex_ii(2026, &lines);

        assert_eq!(annex.rows.len(), 2, "coded + uncoded buckets");
        let uncoded = annex
            .rows
            .iter()
            .find(|r| r.account_code.is_none())
            .expect("uncoded row kept");
        assert_eq!(uncoded.budgeted, Decimal::new(250, 0));
        assert_eq!(uncoded.variance, Decimal::ZERO);
        let coded = annex
            .rows
            .iter()
            .find(|r| r.account_code.as_deref() == Some("602"))
            .expect("coded row");
        assert_eq!(coded.budgeted, Decimal::new(1500, 0));
        assert_eq!(coded.actual, Decimal::new(800, 0));
        assert_eq!(coded.variance, Decimal::new(-700, 0));

        assert_eq!(annex.total_budgeted, Decimal::new(1750, 0));
        assert_eq!(annex.total_actual, Decimal::new(1050, 0));
        assert_eq!(annex.total_variance, Decimal::new(-700, 0));
    }

    #[test]
    fn annex_ii_on_an_empty_budget_reports_zero_totals() {
        let annex = build_annex_ii(2026, &[]);
        assert!(annex.rows.is_empty());
        assert_eq!(annex.total_budgeted, Decimal::ZERO);
        assert_eq!(annex.total_variance, Decimal::ZERO);
    }

    #[test]
    fn annex_iii_balance_is_collected_minus_manual_spend() {
        let mut manual = AnnexManualValues::new();
        manual.insert(AnnexManualKey::WorksFundSpent, Decimal::new(30, 0));
        let annex = build_annex_iii(2026, &works_fund(100, 70), &manual);
        assert_eq!(annex.called, Decimal::new(100, 0));
        assert_eq!(annex.collected, Decimal::new(70, 0));
        assert_eq!(annex.spent, Some(Decimal::new(30, 0)));
        assert_eq!(annex.balance, Some(Decimal::new(40, 0)));
        assert!(annex.manual_values_missing.is_empty());
    }

    #[test]
    fn annex_iii_without_manual_spend_signals_the_gap() {
        let annex = build_annex_iii(2026, &works_fund(0, 0), &AnnexManualValues::new());
        assert_eq!(annex.spent, None);
        assert_eq!(annex.balance, None);
        assert_eq!(
            annex.manual_values_missing,
            vec![AnnexManualKey::WorksFundSpent]
        );
    }

    #[test]
    fn annex_i_reports_each_missing_manual_value() {
        let mut manual = AnnexManualValues::new();
        manual.insert(AnnexManualKey::BankBalanceCurrent, Decimal::new(-120, 2));
        let annex = build_annex_i(2026, Vec::new(), &works_fund(0, 0), &manual);
        assert_eq!(annex.receivables_total, Decimal::ZERO);
        assert_eq!(annex.bank_balance_current, Some(Decimal::new(-120, 2)));
        assert_eq!(
            annex.manual_values_missing,
            vec![
                AnnexManualKey::BankBalanceWorksFund,
                AnnexManualKey::SupplierDebts
            ]
        );
    }

    #[test]
    fn parsing_an_unknown_manual_key_is_a_validation_error() {
        let err = AnnexManualKey::parse("not_a_key").expect_err("unknown key");
        match err {
            AppError::Validation(msg) => assert_eq!(msg, "errors.annexes.unknown_key"),
            other => panic!("expected Validation, got {other:?}"),
        }
        assert_eq!(
            AnnexManualKey::parse("works_fund_spent").expect("known key"),
            AnnexManualKey::WorksFundSpent
        );
    }

    #[test]
    fn only_bank_balances_allow_negative_amounts() {
        assert!(AnnexManualKey::BankBalanceCurrent.allows_negative());
        assert!(AnnexManualKey::BankBalanceWorksFund.allows_negative());
        assert!(!AnnexManualKey::SupplierDebts.allows_negative());
        assert!(!AnnexManualKey::WorksFundSpent.allows_negative());
    }
}
