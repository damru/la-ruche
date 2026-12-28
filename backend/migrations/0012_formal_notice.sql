-- EP-004-S11: formal notices (mise en demeure) for arrears recovery
-- (art. 19-2 loi 1965, LEGAL.md Â§4.7).
-- A formal notice is a legal act: append-only, no UPDATE/DELETE exposed
-- (ADR-009). The only later write is linking a judicial proceeding.

CREATE TYPE notice_method AS ENUM (
    'registered_mail',  -- lettre recommandÃ©e
    'hand_delivery',    -- remise en main propre
    'bailiff',          -- acte d'huissier
    'other'
);

CREATE TABLE formal_notice (
    id             UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    building_id    UUID NOT NULL REFERENCES building(id),
    unit_id        UUID NOT NULL REFERENCES unit(id),
    sent_at        DATE NOT NULL,
    amount         NUMERIC(12, 2) NOT NULL CHECK (amount > 0),
    method         notice_method NOT NULL,
    note           TEXT,
    proceeding_id  UUID REFERENCES judicial_proceeding(id),
    created_by     UUID NOT NULL REFERENCES user_account(id),
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX formal_notice_unit_idx ON formal_notice (unit_id, sent_at DESC);
