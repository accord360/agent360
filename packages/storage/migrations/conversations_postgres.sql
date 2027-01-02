
CREATE OR REPLACE FUNCTION agent360_conversation_projection(s agent360_state) RETURNS void
LANGUAGE plpgsql AS $$
DECLARE doc jsonb; app text; owner_key text; cid text;
BEGIN
 IF s.scope <> 'conversations' THEN RETURN; END IF;
 doc:=s.value::jsonb;
 app:=doc->>'application'; owner_key:=doc->>'caller'; cid:=doc->>'id';
 IF app IS NULL OR owner_key IS NULL OR cid IS NULL OR s.key IS DISTINCT FROM
   ('['||to_json(app)::text||','||to_json(owner_key)::text||','||to_json(cid)::text||']')
 THEN RETURN; END IF;
 INSERT INTO conversations VALUES(app,owner_key,cid,doc->>'user_id',s.state_id);
 INSERT INTO conversation_messages
 SELECT app,owner_key,cid,m->>'id',ordinal-1,
    CASE WHEN m->>'id'=(m->>'run_id')||'/incoming' AND m->>'author'=owner_key
         AND (m->>'author_user' IS NULL OR m->>'author_user'=doc->>'user_id') THEN 'incoming'
         WHEN m->>'author'<>owner_key AND m->>'author_user' IS NULL AND
           (m->>'id'=(m->>'run_id')||'/result' OR
           (starts_with(m->>'id',(m->>'run_id')||'/'||(m->>'author')||'/') AND right(m->>'id',6)='/reply')) THEN 'reply'
         ELSE 'other' END,m->>'run_id'
 FROM (SELECT m,ordinal,count(*) OVER(PARTITION BY m->>'id') AS copies
    FROM jsonb_array_elements(CASE WHEN jsonb_typeof(doc->'messages')='array' THEN doc->'messages' ELSE '[]'::jsonb END)
    WITH ORDINALITY AS entries(m,ordinal)) q
 WHERE copies=1 AND m->>'id' IS NOT NULL;
END $$;
CREATE OR REPLACE FUNCTION agent360_conversation_write() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='UPDATE' AND OLD.scope='conversations' THEN
   DELETE FROM conversations WHERE state_id=OLD.state_id;
 END IF;
 IF NEW.scope='conversations' THEN PERFORM agent360_conversation_projection(NEW); END IF;
 RETURN NEW;
END $$;
DROP TRIGGER IF EXISTS agent360_conversation_write ON agent360_state;
CREATE TRIGGER agent360_conversation_write AFTER INSERT OR UPDATE ON agent360_state
 FOR EACH ROW EXECUTE FUNCTION agent360_conversation_write();
SELECT agent360_conversation_projection(s) FROM agent360_state s WHERE scope='conversations'
 AND NOT EXISTS (SELECT 1 FROM conversations c WHERE c.state_id=s.state_id);
CREATE OR REPLACE VIEW workflow_run_messages AS
 SELECT w.application,w.caller,w.workflow_run_id,c.conversation_id,m.message_id,m.role,m.position_index
 FROM workflow_runs w
 JOIN agent360_state s ON s.state_id=w.state_id AND s.scope='execution:'||w.application AND s.key=w.workflow_run_id
 JOIN conversations c ON c.application=w.application AND c.caller=w.caller AND c.conversation_id=s.value::jsonb->'context'->>'conversation'
   AND (c.user_id IS NULL OR c.user_id=w.user_id)
 JOIN conversation_messages m ON m.application=c.application AND m.caller=c.caller
   AND m.conversation_id=c.conversation_id AND m.recorded_run_id=w.workflow_run_id
 WHERE m.role IN ('incoming','reply');
