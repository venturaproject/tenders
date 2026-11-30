CREATE TABLE IF NOT EXISTS manual_tender_sync_jobs (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    status TEXT NOT NULL CHECK (status IN ('queued', 'running', 'success', 'failed')),
    requested_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    started_at TIMESTAMPTZ,
    finished_at TIMESTAMPTZ,
    tenders_processed INTEGER,
    error TEXT
);

CREATE INDEX IF NOT EXISTS manual_tender_sync_jobs_queue_idx
    ON manual_tender_sync_jobs(requested_at)
    WHERE status = 'queued';
