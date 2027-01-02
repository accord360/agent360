
CREATE VIEW IF NOT EXISTS conversation_source AS
 SELECT state_id,json_extract(value,'$.application') AS application,
 json_extract(value,'$.caller') AS caller,json_extract(value,'$.id') AS conversation_id,
 json_extract(value,'$.user_id') AS user_id
 FROM agent360_state WHERE scope='conversations'
 AND key=json_array(json_extract(value,'$.application'),json_extract(value,'$.caller'),json_extract(value,'$.id'))
 AND json_extract(value,'$.id') IS NOT NULL AND json_extract(value,'$.application') IS NOT NULL
 AND json_extract(value,'$.caller') IS NOT NULL;

CREATE TRIGGER IF NOT EXISTS conversation_entries AFTER INSERT ON conversations BEGIN
 INSERT INTO conversation_messages
 SELECT NEW.application,NEW.caller,NEW.conversation_id,mid,ordinal,
    CASE WHEN mid=run||'/incoming' AND author=NEW.caller
           AND (uid IS NULL OR uid=NEW.user_id) THEN 'incoming'
         WHEN author<>NEW.caller AND uid IS NULL AND
           (mid=run||'/result' OR (instr(mid,run||'/'||author||'/')=1 AND substr(mid,-6)='/reply')) THEN 'reply'
         ELSE 'other' END,run
 FROM (SELECT json_extract(m.value,'$.id') mid, m.key ordinal,json_extract(m.value,'$.run_id') run,
       json_extract(m.value,'$.author') author,json_extract(m.value,'$.author_user') uid,
       count(*) OVER(PARTITION BY json_extract(m.value,'$.id')) copies
       FROM agent360_state s,json_each(s.value,'$.messages') m
       WHERE s.state_id=NEW.state_id AND m.type='object' AND json_type(s.value,'$.messages')='array')
 WHERE copies=1 AND mid IS NOT NULL;
END;
CREATE TRIGGER IF NOT EXISTS conversation_insert AFTER INSERT ON agent360_state WHEN NEW.scope='conversations' BEGIN
 INSERT INTO conversations SELECT application,caller,conversation_id,user_id,state_id
 FROM conversation_source WHERE state_id=NEW.state_id;
END;
CREATE TRIGGER IF NOT EXISTS conversation_update AFTER UPDATE ON agent360_state WHEN OLD.scope='conversations' OR NEW.scope='conversations' BEGIN
 DELETE FROM conversations WHERE state_id=OLD.state_id;
 INSERT INTO conversations SELECT application,caller,conversation_id,user_id,state_id
 FROM conversation_source WHERE state_id=NEW.state_id;
END;
INSERT INTO conversations SELECT application,caller,conversation_id,user_id,state_id FROM conversation_source s
 WHERE NOT EXISTS (SELECT 1 FROM conversations c WHERE c.state_id=s.state_id);
CREATE VIEW IF NOT EXISTS workflow_run_messages AS
 SELECT w.application,w.caller,w.workflow_run_id,c.conversation_id,m.message_id,m.role,m.position_index
 FROM workflow_runs w
 JOIN agent360_state s ON s.state_id=w.state_id AND s.scope='execution:'||w.application AND s.key=w.workflow_run_id
 JOIN conversations c ON c.application=w.application AND c.caller=w.caller AND c.conversation_id=json_extract(s.value,'$.context.conversation')
   AND (c.user_id IS NULL OR c.user_id=w.user_id)
 JOIN conversation_messages m ON m.application=c.application AND m.caller=c.caller
   AND m.conversation_id=c.conversation_id AND m.recorded_run_id=w.workflow_run_id
 WHERE m.role IN ('incoming','reply');
