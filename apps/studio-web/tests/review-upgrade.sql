-- Run with psql from the repository root. Confine the upgrade to a fresh,
-- rolled-back schema even when the target already has a populated catalog.
\set ON_ERROR_STOP on
BEGIN;
CREATE SCHEMA studio_upgrade_test;
SET LOCAL search_path = studio_upgrade_test;
\i packages/storage/migrations/catalog.sql
INSERT INTO agent360_config_snapshots VALUES ('fixture',7,'prior','{}',now());
INSERT INTO agent360_components VALUES ('fixture','prompt/a',3,'{}',false);
INSERT INTO agent360_component_versions VALUES ('fixture','prompt/a',3,'{}','source','prior',now());
INSERT INTO agent360_config_drafts VALUES ('fixture','draft',7,'prompt/a','{}','author');
\i packages/storage/migrations/source_reviews.sql
INSERT INTO agent360_source_reviews VALUES ('fixture','author','prompt/a','v','object','digest','branch','draft',1);
INSERT INTO agent360_source_audit VALUES ('event','fixture','author','save','object','saved',1);
\i packages/storage/migrations/source_reviews.sql
DO $$
BEGIN
    ASSERT (SELECT generation FROM agent360_config_snapshots) = 7;
    ASSERT (SELECT active_revision FROM agent360_components) = 3;
    ASSERT (SELECT revision FROM agent360_component_versions) = 3;
    ASSERT (SELECT base FROM agent360_config_drafts) = 7;
    ASSERT (SELECT state FROM agent360_source_reviews) = 'draft';
    ASSERT (SELECT count(*) FROM agent360_source_audit) = 1;
END $$;
ROLLBACK;
