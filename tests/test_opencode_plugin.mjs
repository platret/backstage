import assert from 'node:assert/strict';
import test from 'node:test';
import { mkdtempSync, mkdirSync, writeFileSync, copyFileSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import plugin from '../agents/backstage/opencode/backstage.js';

test('opencode installs the bundled MCP and skill without replacing personal configuration', async () => {
  assert.equal(plugin.id, 'backstage');
  const hooks = await plugin.server();
  const config = {};
  await hooks.config(config);
  assert.equal(config.mcp.backstage.type, 'local');
  assert.ok(config.mcp.backstage.command[0].endsWith('/agents/backstage/scripts/backstage'));
  assert.equal(config.mcp.backstage.command[1], 'mcp');
  assert.ok(config.skills.paths[0].endsWith('/agents/backstage/skills/backstage'));
  assert.equal(config.permission.backstage_screen_frame, 'deny');
  assert.equal(config.permission.backstage_stop_agent, 'deny');
  await hooks.config(config);
  assert.equal(config.skills.paths.length, 1);
  const personal = { mcp: { backstage: { enabled: false } }, skills: { paths: ['/personal'] } };
  await hooks.config(personal);
  assert.deepEqual(personal.mcp.backstage, { enabled: false });
  assert.equal(personal.permission, undefined);
  assert.equal(personal.skills.paths[0], '/personal');
});

test('opencode caches a stable brief for each session, including concurrent requests, and clears deleted sessions', async () => {
  const root = mkdtempSync(join(tmpdir(), 'backstage-opencode-'));
  try {
    mkdirSync(join(root, 'opencode'));
    mkdirSync(join(root, 'scripts'));
    writeFileSync(join(root, 'package.json'), '{"type":"module"}');
    copyFileSync(
      new URL('../agents/backstage/opencode/backstage.js', import.meta.url),
      join(root, 'opencode/backstage.js'),
    );
    writeFileSync(
      join(root, 'scripts/status'),
      `#!/usr/bin/env node
import fs from 'node:fs';
import {fileURLToPath} from 'node:url';
const file=fileURLToPath(new URL('../calls',import.meta.url));
fs.appendFileSync(file,'x');
console.log('Backstage: '+fs.readFileSync(file,'utf8').length);
`,
      { mode: 0o755 },
    );
    const { default: isolated } = await import(pathToFileURL(join(root, 'opencode/backstage.js')));
    const hooks = await isolated.server();
    const transform = hooks['experimental.chat.system.transform'];
    const first = { system: ['Personal instruction'] };
    const second = { system: [] };
    await Promise.all([
      transform({ sessionID: 'one' }, first),
      transform({ sessionID: 'one' }, second),
    ]);
    assert.deepEqual(first.system, ['Personal instruction', 'Backstage: 1']);
    assert.deepEqual(second.system, ['Backstage: 1']);
    await transform({ sessionID: 'one' }, first);
    assert.equal(first.system.length, 2);
    await transform({ sessionID: 'two' }, { system: [] });
    assert.equal(readFileSync(join(root, 'calls'), 'utf8').length, 2);
    await hooks.event({ event: { type: 'session.deleted', properties: { info: { id: 'one' } } } });
    const fresh = { system: [] };
    await transform({ sessionID: 'one' }, fresh);
    assert.deepEqual(fresh.system, ['Backstage: 3']);
    writeFileSync(join(root, 'scripts/status'), '#!/bin/sh\nexit 1\n', { mode: 0o755 });
    const failed = { system: ['Keep me'] };
    await transform({ sessionID: 'failed' }, failed);
    assert.deepEqual(failed.system, ['Keep me']);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('opencode leaves non-session requests alone and refuses only shell actor overrides', async () => {
  const hooks = await plugin.server();
  const output = { system: ['Existing'] };
  await hooks['experimental.chat.system.transform']({}, output);
  assert.deepEqual(output.system, ['Existing']);
  await hooks['tool.execute.before']({ tool: 'bash' }, { args: { command: 'backstage doctor' } });
  await hooks['tool.execute.before']({ tool: 'write' }, { args: { command: 'BACKSTAGE_ACTOR' } });
  await assert.rejects(
    hooks['tool.execute.before'](
      { tool: 'bash' },
      { args: { command: 'BACKSTAGE_ACTOR=viewer backstage resume' } },
    ),
    /Only the person/,
  );
});

test('opencode gives each shell command the root of its session tree', async () => {
  const parents = { child: 'parent', parent: 'root', broken: 'gone' };
  const asked = [];
  const client = {
    session: {
      get: async ({ path: { id } }) => {
        asked.push(id);
        if (id === 'gone') throw new Error('no such session');
        return { data: { id, parentID: parents[id] } };
      },
    },
  };
  const hooks = await plugin.server({ client });
  const env = async (input) => {
    const output = { env: {} };
    await hooks['shell.env'](input, output);
    return output.env;
  };

  assert.deepEqual(await env({ cwd: '/', sessionID: 'child' }), {
    BACKSTAGE_OPENCODE_SESSION: 'root',
    BACKSTAGE_OPENCODE_PID: String(process.pid),
  });
  assert.deepEqual(await env({ cwd: '/', sessionID: 'root' }), {
    BACKSTAGE_OPENCODE_SESSION: 'root',
    BACKSTAGE_OPENCODE_PID: String(process.pid),
  });
  assert.deepEqual(await env({ cwd: '/', sessionID: 'broken' }), {
    BACKSTAGE_OPENCODE_SESSION: 'gone',
    BACKSTAGE_OPENCODE_PID: String(process.pid),
  });
  assert.deepEqual(await env({ cwd: '/' }), {}, 'a terminal of the person names no session');
  assert.deepEqual(await env({ cwd: '/', sessionID: 'not plain' }), {});

  const before = asked.length;
  await env({ cwd: '/', sessionID: 'child' });
  assert.equal(asked.length, before, 'each root is looked up once');

  const failing = await plugin.server({
    client: {
      session: {
        get: () => {
          throw new Error('down');
        },
      },
    },
  });
  const output = { env: {} };
  await failing['shell.env']({ cwd: '/', sessionID: 'ses_alone' }, output);
  assert.deepEqual(output.env, {
    BACKSTAGE_OPENCODE_SESSION: 'ses_alone',
    BACKSTAGE_OPENCODE_PID: String(process.pid),
  });
});

test('opencode asks for a new brief after a session is compacted', async () => {
  const root = mkdtempSync(join(tmpdir(), 'backstage-opencode-'));
  try {
    mkdirSync(join(root, 'opencode'));
    mkdirSync(join(root, 'scripts'));
    writeFileSync(join(root, 'package.json'), '{"type":"module"}');
    copyFileSync(
      new URL('../agents/backstage/opencode/backstage.js', import.meta.url),
      join(root, 'opencode/backstage.js'),
    );
    writeFileSync(
      join(root, 'scripts/status'),
      `#!/usr/bin/env node
import fs from 'node:fs';
import {fileURLToPath} from 'node:url';
const file=fileURLToPath(new URL('../calls',import.meta.url));
fs.appendFileSync(file,'x');
console.log('Backstage: '+fs.readFileSync(file,'utf8').length+' '+process.env.BACKSTAGE_OPENCODE_SESSION+' '+process.env.BACKSTAGE_OPENCODE_PID);
`,
      { mode: 0o755 },
    );
    const { default: isolated } = await import(pathToFileURL(join(root, 'opencode/backstage.js')));
    const hooks = await isolated.server();
    const transform = hooks['experimental.chat.system.transform'];
    const first = { system: [] };
    await transform({ sessionID: 'ses_one' }, first);
    assert.deepEqual(
      first.system,
      [`Backstage: 1 ses_one ${process.pid}`],
      'the brief knows its session',
    );
    await hooks.event({
      event: { type: 'session.compacted', properties: { sessionID: 'ses_one' } },
    });
    const after = { system: [] };
    await transform({ sessionID: 'ses_one' }, after);
    assert.deepEqual(after.system, [`Backstage: 2 ses_one ${process.pid}`]);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
