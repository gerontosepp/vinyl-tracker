-- #419: admin role and active flag for user management.
-- is_admin  – only admins may manage other users.
-- is_active – a blocked user can neither log in nor keep existing sessions.
ALTER TABLE app_user ADD COLUMN is_admin BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE app_user ADD COLUMN is_active BOOLEAN NOT NULL DEFAULT TRUE;

-- Existing installations: promote the oldest user so there is a working admin.
-- On a fresh (empty) database this is a no-op; the first-run user becomes admin anyway.
UPDATE app_user
SET is_admin = TRUE
WHERE id = (SELECT MIN(id) FROM app_user);

-- Deleting a user must not be blocked by their collection or listen rows.
ALTER TABLE collection_item DROP CONSTRAINT IF EXISTS fk_collection_item_user;
ALTER TABLE collection_item
    ADD CONSTRAINT fk_collection_item_user
    FOREIGN KEY (user_id) REFERENCES app_user (id) ON DELETE CASCADE;

ALTER TABLE listen_event DROP CONSTRAINT IF EXISTS fk_listen_event_user;
ALTER TABLE listen_event
    ADD CONSTRAINT fk_listen_event_user
    FOREIGN KEY (user_id) REFERENCES app_user (id) ON DELETE CASCADE;
