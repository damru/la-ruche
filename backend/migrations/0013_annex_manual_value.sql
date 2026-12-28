-- EP-004-S13: manual inputs for the legal accounting annexes (décret 14/03/2005)
-- — values the app cannot derive: bank balances, supplier debts, works-fund spend.
-- Keys are constrained in domain (`AnnexManualKey`), not in SQL: the key list is
-- expected to evolve with the annexes, not with the schema.
-- Numbered 0013 because 0012 is held by the open EP-004-S11 PR (#244).
CREATE TABLE annex_manual_value (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    budget_id UUID NOT NULL REFERENCES budget(id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    amount NUMERIC(12,2) NOT NULL,
    updated_by UUID NOT NULL REFERENCES user_account(id),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (budget_id, key)
);