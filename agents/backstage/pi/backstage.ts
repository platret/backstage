// Backstage in Pi: direct MCP tools, a stable session brief, and the guard
// reserving actions as the person for Backstage's own views.
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import type { ExtensionAPI } from '@earendil-works/pi-coding-agent';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const refusal =
  'Only the person resumes agents or acts as the person in Backstage. Ask them to use the Backstage menu bar.';

export default function (pi: ExtensionAPI) {
  process.env.BACKSTAGE_PI_PID = String(process.pid);
  pi.registerMcpServer('backstage', {
    command: join(root, 'scripts/backstage'),
    args: ['mcp'],
    // Pi does not render MCP Apps. Expose only the model-facing tools; the
    // view's own polling and controls stay hidden even on older Backstage builds.
    exposure: 'hidden',
    toolExposure: {
      backstage_status: 'direct',
      show_screen: 'direct',
      take_screenshot: 'direct',
    },
    description: "See and use Mac apps in Backstage's hidden helper login.",
  });

  let status: Promise<string> | undefined;
  const brief = () =>
    (status ??= pi
      .exec(join(root, 'scripts/status'), [], { timeout: 5000 })
      .then((result) => (result.killed || result.code !== 0 ? '' : result.stdout.trim()))
      .catch(() => ''));

  pi.on('session_start', () => {
    process.env.BACKSTAGE_PI_PID = String(process.pid);
    status = undefined;
    void brief();
  });

  pi.on('before_agent_start', async (event) => {
    const line = await brief();
    if (line) event.systemPromptOptions.sections.backstage = line;
  });

  pi.on('tool_call', (event) => {
    if (event.toolName !== 'bash' && event.toolName !== 'powershell') return;
    if (JSON.stringify(event.input).includes('BACKSTAGE_ACTOR'))
      return { block: true, reason: refusal };
  });
}
