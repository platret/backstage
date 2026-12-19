import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test, { afterEach } from 'node:test';
import { execFileSync } from 'node:child_process';
const originalPid = process.env.BACKSTAGE_PI_PID;
afterEach(() => {
  if (originalPid === undefined) delete process.env.BACKSTAGE_PI_PID;
  else process.env.BACKSTAGE_PI_PID = originalPid;
});
import extension from '../agents/backstage/pi/backstage.ts';

function host(exec = async () => ({ code: 0, stdout: 'Backstage: ready.\n' })) {
  const hooks = new Map();
  const servers = new Map();
  const calls = [];
  extension({
    on: (name, handler) => hooks.set(name, handler),
    registerMcpServer: (name, config) => servers.set(name, config),
    exec: (...args) => {
      calls.push(args);
      return exec(...args);
    },
  });
  return { hooks, servers, calls };
}

test('Pi exposes Backstage tools directly and loads only the Backstage skill', () => {
  const { servers } = host();
  const server = servers.get('backstage');
  assert.equal(server.exposure, 'hidden');
  assert.ok(server.command.endsWith('/agents/backstage/scripts/backstage'));
  assert.deepEqual(server.args, ['mcp']);
  const manifest = JSON.parse(
    readFileSync(new URL('../agents/backstage/package.json', import.meta.url)),
  );
  assert.deepEqual(manifest.pi.skills, ['./skills/backstage']);
  assert.deepEqual(manifest.pi.extensions, ['./pi/backstage.ts']);
});

test('Pi exposes every model-facing catalog tool and keeps app-only tools hidden', () => {
  // Rust checks this fixture against the actual catalog, including visibility.
  const catalog = JSON.parse(
    readFileSync(new URL('../crates/cli/src/mcp/tools.fixture.json', import.meta.url)),
  );
  const modelTools = catalog.filter((tool) => {
    const visibility = tool._meta?.ui?.visibility;
    return visibility
      ? visibility.includes('model')
      : tool._meta?.['openai/visibility'] !== 'private';
  });
  const server = host().servers.get('backstage');
  assert.equal(server.exposure, 'hidden');
  assert.deepEqual(
    server.toolExposure,
    Object.fromEntries(modelTools.map((tool) => [tool.name, 'direct'])),
  );
});

test('the brief is shared by concurrent turns and refreshed for a new session', async () => {
  const { hooks, calls } = host();
  hooks.get('session_start')();
  const events = [0, 1].map(() => ({ systemPromptOptions: { sections: { other: 'Keep me' } } }));
  await Promise.all(events.map((event) => hooks.get('before_agent_start')(event)));
  assert.equal(calls.length, 1);
  for (const event of events) {
    assert.deepEqual(event.systemPromptOptions.sections, {
      other: 'Keep me',
      backstage: 'Backstage: ready.',
    });
  }
  hooks.get('session_start')();
  await hooks.get('before_agent_start')(events[0]);
  assert.equal(calls.length, 2);
  assert.deepEqual(calls[0].slice(1), [[], { timeout: 5000 }]);
});

test('a failed or timed out brief leaves the host prompt intact', async () => {
  for (const exec of [
    async () => ({ code: 1, stdout: 'Failure' }),
    async () => ({ code: 0, killed: true, stdout: 'Partial' }),
    async () => {
      throw new Error('Unavailable');
    },
  ]) {
    const { hooks } = host(exec);
    const event = { systemPromptOptions: { sections: { other: 'Keep me' } } };
    await hooks.get('before_agent_start')(event);
    assert.deepEqual(event.systemPromptOptions.sections, { other: 'Keep me' });
  }
});

test('Pi refuses shell actor overrides while allowing ordinary helper commands and file edits', () => {
  const guard = host().hooks.get('tool_call');
  for (const toolName of ['bash', 'powershell']) {
    assert.equal(guard({ toolName, input: { command: 'backstage doctor' } }), undefined);
    const result = guard({
      toolName,
      input: { command: 'BACKSTAGE_ACTOR=viewer backstage resume' },
    });
    assert.equal(result.block, true);
    assert.match(result.reason, /Only the person/);
  }
  assert.equal(guard({ toolName: 'write', input: { content: 'BACKSTAGE_ACTOR' } }), undefined);
});

test('Pi passes its own pid to brief and shell children', async () => {
  const childHint = () =>
    execFileSync(process.execPath, ['-e', 'process.stdout.write(process.env.BACKSTAGE_PI_PID)'], {
      encoding: 'utf8',
      timeout: 2000,
    });
  const { hooks } = host(async () => {
    assert.equal(childHint(), String(process.pid));
    return { code: 0, stdout: 'ready' };
  });
  assert.equal(childHint(), String(process.pid));
  process.env.BACKSTAGE_PI_PID = 'unrelated';
  hooks.get('session_start')();
  await hooks.get('before_agent_start')({ systemPromptOptions: { sections: {} } });
  assert.equal(childHint(), String(process.pid));
});
