CREATE EXTENSION IF NOT EXISTS pg_trgm;

CREATE INDEX IF NOT EXISTS tenders_title_trgm_idx
    ON tenders USING GIN ((data->>'title') gin_trgm_ops);

CREATE INDEX IF NOT EXISTS tenders_summary_trgm_idx
    ON tenders USING GIN ((data->>'summary') gin_trgm_ops);
