#!/usr/bin/env python3
"""Verify API+PostgreSQL recreation in an isolated Compose project; retain its volume."""
import argparse
import json
import os
import socket
import subprocess
import tempfile
import time
import urllib.request
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--image', required=True, help='Locally built GTM agents image')
    parser.add_argument('--network-override', type=Path,
                        help='Compose override with unused subnets for the isolated test')
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    project = f'agent360-acceptance-{int(time.time())}-{os.getpid()}'
    run_id = f'{project}-persistence'
    environment = {key: value for key, value in os.environ.items()
                   if key != 'COMPOSE_PROFILES' and not key.startswith(('AGENT360_', 'NGROK_'))
                   and key not in {'GEMINI_API_KEY', 'OPENAI_API_KEY', 'ANTHROPIC_API_KEY'}}
    with socket.socket() as listener:
        listener.bind(('127.0.0.1', 0))
        port = listener.getsockname()[1]

    def command(arguments, timeout=60):
        result = subprocess.run(arguments, cwd=root, env=environment, capture_output=True,
                                text=True, timeout=timeout)
        if result.returncode:
            raise RuntimeError(f'Acceptance command failed: {arguments[:3]} (details suppressed)')
        return result.stdout

    with tempfile.TemporaryDirectory(prefix='agent360-compose-acceptance-') as directory:
        fixture_env = Path(directory) / '.env'
        fixture_env.write_text('AGENT360_EXAMPLE_TOKEN=acceptance-local-only\n'
                               'AGENT360_COMPOSE_POSTGRES_PASSWORD=acceptance-local-db-only\n'
                               'AGENT360_GTM_AGENTS_SLACK_MODE=fixture\n'
                               'GEMINI_API_KEY=unused-no-inference\n')
        fixture_env.chmod(0o600)
        def profile_config(profile):
            return json.loads(command([
                'docker', 'compose', '--profile', profile, '-f', str(root / 'docker-compose.yaml'),
                '--env-file', str(fixture_env), 'config', '--format', 'json',
            ]))

        config = profile_config('gtm-agents')
        expected = {'example-gtm-agents-postgres', 'example-gtm-agents-harness',
                    'example-gtm-agents-studio-web', 'ngrok', 'slack-tunnel-check',
                    'telemetry-init', 'victoria-traces', 'victoria-logs', 'victoria-metrics'}
        if set(config['services']) != expected:
            raise RuntimeError('Unexpected GTM Compose services')
        full = profile_config('full')
        if set(full['services']) != expected:
            raise RuntimeError('Unexpected full Compose services')
        for profile in (config, full):
            services = profile['services']
            for suffix, host_port, target in [('harness', 8000, 3600), ('studio-web', 3000, 3612)]:
                binding, = services['example-gtm-agents-' + suffix]['ports']
                assert binding['host_ip'] == '127.0.0.1'
                assert (int(binding['published']), binding['target']) == (host_port, target)
            studio = services['example-gtm-agents-studio-web']['environment']
            assert studio['AGENT360_STUDIO_LABEL'] == 'GTM Agents'
            assert 'AGENT360_EXAMPLE_STUDIO_TOKEN' not in studio
            mounts = services['example-gtm-agents-studio-web']['volumes']
            assert [(m['target'], m['read_only']) for m in mounts] == [
                ('/studio-ipc', True), ('/source-ipc', True), ('/ipc', True)]
            assert not studio.get('AGENT360_STUDIO_WRITER') and not studio.get('AGENT360_STUDIO_READER')
            assert not services['example-gtm-agents-harness']['environment'].get('AGENT360_STUDIO_LINKED')
            assert studio['STUDIO_ORIGIN'] == 'http://127.0.0.1:3000'
            assert 'http://example-gtm-agents-harness:3600' in services['ngrok']['command']
        fixture_env.write_text(fixture_env.read_text() + 'AGENT360_LOCAL_REPOSITORY=local/demo\n'
                               'AGENT360_LOCAL_BRANCH=topic\nAGENT360_STUDIO_SOURCE=full\n')
        discovery = profile_config('full')['services']
        assert set(discovery) == expected | {'example-gtm-agents-source'}
        assert not discovery['example-gtm-agents-studio-web']['environment']['AGENT360_STUDIO_WRITER']
        fixture_env.write_text(fixture_env.read_text().replace('STUDIO_SOURCE=full', 'STUDIO_LINKED=full'))
        linked = profile_config('full')['services']
        assert set(linked) == set(discovery) | {'example-gtm-agents-writer'}
        assert linked['example-gtm-agents-harness']['environment']['AGENT360_STUDIO_LINKED']
        web = linked['example-gtm-agents-studio-web']
        assert web['environment']['AGENT360_STUDIO_WRITER'] == '/ipc/writer.sock'
        assert web['environment']['AGENT360_STUDIO_READER'] == '/source-ipc/source.sock'
        assert all(m['read_only'] and m['type'] == 'volume' for m in web['volumes'])
        for suffix in ('source', 'writer'):
            connector = linked['example-gtm-agents-' + suffix]
            assert connector['network_mode'] == 'none' and not connector.get('ports')
            writable = [m['target'] for m in connector['volumes'] if m['type'] == 'bind' and not m.get('read_only')]
            assert writable == (['/repo/apps/examples/gtm-agents/src'] if suffix == 'writer' else [])
        # Only the persistence pair runs in this isolated test.
        config.pop('secrets', None)
        config['name'] = project
        config['services'] = {name: config['services'][name]
                              for name in ['example-gtm-agents-postgres', 'example-gtm-agents-harness']}
        config['services']['example-gtm-agents-postgres']['ports'] = []
        api = config['services']['example-gtm-agents-harness']
        # No connection to live telemetry or credentials in the isolated persistence test.
        config['networks'].pop('telemetry')
        api['networks'].pop('telemetry')
        api['depends_on'].pop('telemetry-init')
        api['volumes'] = [v for v in api['volumes'] if v['target'] != '/telemetry-key']
        api['environment'] = {k:v for k,v in api['environment'].items()
                              if not k.startswith(('AGENT360_VICTORIA','OTEL_'))}
        api.pop('build', None)
        api['image'] = args.image
        api['ports'] = [{'target': 3600, 'published': str(port), 'host_ip': '127.0.0.1',
                         'protocol': 'tcp'}]
        for specification in config.get('networks', {}).values():
            specification.pop('name', None)
        for specification in config.get('volumes', {}).values():
            specification.pop('name', None)
        configuration = Path(directory) / 'compose.json'
        configuration.write_text(json.dumps(config))
        configuration.chmod(0o600)
        compose = ['docker', 'compose', '--profile', 'gtm-agents', '-p', project, '-f', str(configuration)]

        if args.network_override:
            compose.extend(['-f', str(args.network_override.resolve())])

        def container_ids():
            return {service: command(compose + ['ps', '-q', service]).strip()
                    for service in config['services']}

        def inspect_run():
            request = urllib.request.Request(f'http://127.0.0.1:{port}/v1/runs/{run_id}',
                                             headers={'Authorization': 'Bearer acceptance-local-only'})
            with urllib.request.urlopen(request, timeout=5) as response:
                return json.load(response)

        def studio_credential():
            # The fixture has no custom token. Never print the generated value.
            base = compose + ['exec', '-T', 'example-gtm-agents-harness']
            token = command(base + ['cat', '/studio-state/token'])
            assert len(token) == 64 and all(c in '0123456789abcdef' for c in token)
            for private, expected in [(True, '200'), (False, '401')]:
                args = base + ['curl', '--silent', '--output', '/dev/null', '--write-out', '%{http_code}']
                if private:
                    args += ['--unix-socket', '/studio-ipc/admin.sock']
                args += ['--config', '-', 'http://127.0.0.1:3600/v1/admin/capabilities']
                result = subprocess.run(args, cwd=root, env=environment, text=True,
                                        input=f'header = "Authorization: Bearer {token}"\n',
                                        capture_output=True, timeout=10)
                assert result.returncode == 0 and result.stdout == expected
            return token

        started = False
        try:
            command(compose + ['config', '--quiet'])
            command(compose + ['up', '-d', '--wait', '--wait-timeout', '50'])
            started = True
            generated = studio_credential()
            before_ids = container_ids()
            command(compose + ['exec', '-T', 'example-gtm-agents-harness', '/usr/local/bin/gtm-agents',
                               'start-cli', 'workflow', 'lead-audit', run_id,
                               '[{"company":"Example","seats":1}]'])
            before = inspect_run()
            assert before['status'] == 'succeeded'
            assert before['workflow'] == 'lead-audit'
            # Explicitly replace BOTH containers while keeping this project's named volume.
            command(compose + ['up', '-d', '--force-recreate', '--wait', '--wait-timeout', '50',
                               'example-gtm-agents-postgres', 'example-gtm-agents-harness'])
            assert studio_credential() == generated, 'Generated Studio token changed on recreation'
            after_ids = container_ids()
            after = inspect_run()
            assert before_ids.keys() == after_ids.keys()
            assert all(before_ids[name] != after_ids[name] for name in before_ids)
            assert before == after, 'Persisted run/attempt/event content changed after recreation'
            print(json.dumps({'passed': True, 'project': project, 'run_id': run_id,
                              'both_containers_recreated': True, 'run_snapshot_unchanged': True,
                              'live_stack_untouched': True,
                              'retained_volume': project + '_postgres-data'}), flush=True)
        finally:
            # Never remove volumes. Also clean up a partially started isolated stack.
            if started or command(compose + ['ps', '-a', '-q']).strip():
                command(compose + ['down'])


if __name__ == '__main__':
    main()
