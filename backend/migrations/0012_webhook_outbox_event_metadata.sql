ALTER TABLE job_webhook_outbox
    ADD COLUMN schema_version INTEGER NOT NULL DEFAULT 1,
    ADD COLUMN occurred_at TIMESTAMPTZ NOT NULL DEFAULT now();
