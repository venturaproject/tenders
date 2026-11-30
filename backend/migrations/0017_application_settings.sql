CREATE TABLE IF NOT EXISTS application_settings (
    id BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (id),
    tender_default_period TEXT NOT NULL DEFAULT 'month',
    tender_default_max_amount DOUBLE PRECISION NOT NULL DEFAULT 70000,
    enabled_tender_sources JSONB NOT NULL DEFAULT '["placsp","aggregated"]'::jsonb,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

INSERT INTO application_settings (id)
VALUES (TRUE)
ON CONFLICT (id) DO NOTHING;
