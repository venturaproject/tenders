ALTER TABLE tenders
    ADD COLUMN IF NOT EXISTS first_seen_at TIMESTAMPTZ NOT NULL DEFAULT now();

CREATE TABLE IF NOT EXISTS tender_saved_searches (
    id             UUID PRIMARY KEY,
    user_id        UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name           TEXT NOT NULL,
    filters        JSONB NOT NULL DEFAULT '{}'::jsonb,
    alerts_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_checked_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS tender_saved_searches_user_idx
    ON tender_saved_searches(user_id, created_at DESC);
CREATE INDEX IF NOT EXISTS tender_saved_searches_alerts_idx
    ON tender_saved_searches(alerts_enabled) WHERE alerts_enabled = TRUE;

CREATE TABLE IF NOT EXISTS tender_notifications (
    id               UUID PRIMARY KEY,
    user_id          UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    saved_search_id  UUID REFERENCES tender_saved_searches(id) ON DELETE CASCADE,
    tender_source_id TEXT REFERENCES tenders(source_id) ON DELETE CASCADE,
    title            TEXT NOT NULL,
    message          TEXT NOT NULL,
    detail_url       TEXT,
    type_color       TEXT NOT NULL DEFAULT 'info',
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    read_at          TIMESTAMPTZ,
    UNIQUE(saved_search_id, tender_source_id)
);
CREATE INDEX IF NOT EXISTS tender_notifications_user_created_idx
    ON tender_notifications(user_id, created_at DESC);
CREATE INDEX IF NOT EXISTS tender_notifications_unread_idx
    ON tender_notifications(user_id, created_at DESC) WHERE read_at IS NULL;
