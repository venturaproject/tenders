CREATE INDEX IF NOT EXISTS tenders_recent_order_idx
    ON tenders (synced_at DESC, expediente);
