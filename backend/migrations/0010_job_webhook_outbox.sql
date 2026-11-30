CREATE TABLE job_webhook_outbox (
    id               UUID PRIMARY KEY,
    event_type       TEXT NOT NULL,
    aggregate_id     UUID NOT NULL,
    target_url        TEXT NOT NULL,
    payload            JSONB NOT NULL,
    attempt_count      INTEGER NOT NULL DEFAULT 0,
    next_attempt_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    locked_at          TIMESTAMPTZ,
    delivered_at       TIMESTAMPTZ,
    last_error         TEXT,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (event_type, aggregate_id)
);
CREATE INDEX job_webhook_outbox_pending_idx
    ON job_webhook_outbox(next_attempt_at, created_at)
    WHERE delivered_at IS NULL AND attempt_count < 12;
