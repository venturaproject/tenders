ALTER TABLE job_webhook_outbox
    ALTER COLUMN next_attempt_at DROP NOT NULL;
