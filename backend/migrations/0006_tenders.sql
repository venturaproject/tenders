CREATE TABLE IF NOT EXISTS tenders (
    source_id       TEXT PRIMARY KEY,
    source          TEXT NOT NULL,
    expediente      TEXT,
    published_dates JSONB NOT NULL DEFAULT '[]'::jsonb,
    amount_ex_vat   DOUBLE PRECISION,
    data            JSONB NOT NULL,
    synced_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS tenders_dates_idx ON tenders USING GIN (published_dates);
CREATE INDEX IF NOT EXISTS tenders_amount_idx ON tenders (amount_ex_vat);
CREATE INDEX IF NOT EXISTS tenders_synced_idx ON tenders (synced_at DESC);
