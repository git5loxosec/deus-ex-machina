import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { StdioClientTransport } from '@modelcontextprotocol/sdk/client/stdio.js';
import { access, constants, readFile } from 'node:fs/promises';
import { delimiter, isAbsolute, join } from 'node:path';
import { fileURLToPath } from 'node:url';

async function main() {
  const [name, tool, raw, ...rest] = process.argv.slice(2);
  let servers = {};
  try {
    servers = JSON.parse(await readFile(new URL('./servers.json', import.meta.url), 'utf8'));
  } catch (error) {
    if (error.code !== 'ENOENT') throw error;
  }
  const binaries = (process.env.PATH || '').split(delimiter).filter(isAbsolute);
  const available = await Promise.all(binaries.map(dir =>
    access(join(dir, 'blender'), constants.X_OK).then(() => true, () => false)));
  if (available.some(Boolean) && !Object.hasOwn(servers, 'blender')) {
    servers.blender = {
      command: process.execPath,
      args: [fileURLToPath(new URL('./blender.mjs', import.meta.url))],
      tools: ['export_glb']
    };
  }
  if (!name) return Object.keys(servers);
  if (!Object.hasOwn(servers, name)) throw Error('Servidor desconocido');
  const {command, args = [], tools} = servers[name];
  if (!isAbsolute(command) || !Array.isArray(tools) || !Array.isArray(args))
    throw Error('Configura un ejecutable absoluto, argumentos y herramientas permitidas');
  if (rest.length || (tool && !tools.includes(tool))) throw Error('Invocación no permitida');
  const client = new Client({name: 'dem', version: '1.0.0'});
  const transport = new StdioClientTransport({command, args, stderr: 'inherit'});
  try {
    await client.connect(transport);
    if (tool) {
      const result = await client.callTool({name: tool, arguments: JSON.parse(raw || '{}')});
      if (result.isError) process.exitCode = 1;
      return result.content.filter(item => item.type === 'text').map(item => item.text);
    }
    let cursor;
    const catalog = [];
    do {
      const page = await client.listTools({cursor});
      catalog.push(...page.tools.filter(item => tools.includes(item.name)));
      cursor = page.nextCursor;
    } while (cursor);
    return catalog;
  } finally {
    await client.close();
  }
}

try {
  console.log(JSON.stringify(await main()));
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
