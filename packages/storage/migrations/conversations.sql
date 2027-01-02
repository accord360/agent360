
-- Content remains exclusively in canonical state. Message references survive
-- either write order. Only the validated join below grants a run association.
CREATE TABLE IF NOT EXISTS conversations (
 application TEXT NOT NULL,
 caller TEXT NOT NULL,
 conversation_id TEXT NOT NULL,
 user_id TEXT,
 state_id TEXT NOT NULL UNIQUE REFERENCES agent360_state(state_id) ON DELETE CASCADE,
 PRIMARY KEY(application,caller,conversation_id)
);
CREATE TABLE IF NOT EXISTS conversation_messages (
 application TEXT NOT NULL,
 caller TEXT NOT NULL,
 conversation_id TEXT NOT NULL,
 message_id TEXT NOT NULL,
 position_index BIGINT NOT NULL,
 role TEXT NOT NULL CHECK(role IN ('incoming','reply','other')),
 recorded_run_id TEXT,
 PRIMARY KEY(application,caller,conversation_id,message_id),
 UNIQUE(application,caller,conversation_id,position_index),
 FOREIGN KEY(application,caller,conversation_id)
   REFERENCES conversations(application,caller,conversation_id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS conversation_messages_run
 ON conversation_messages(application,recorded_run_id,caller,conversation_id,role);
CREATE INDEX IF NOT EXISTS conversations_user ON conversations(application,user_id,conversation_id);
