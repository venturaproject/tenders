ALTER TABLE manual_tender_sync_jobs
    ALTER COLUMN user_id DROP NOT NULL,
    ADD COLUMN api_client_id UUID REFERENCES api_clients(id) ON DELETE CASCADE;

ALTER TABLE manual_tender_sync_jobs
    ADD CONSTRAINT manual_tender_sync_jobs_one_requester
    CHECK ((user_id IS NULL) <> (api_client_id IS NULL));
