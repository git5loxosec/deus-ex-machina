import { Server } from '@modelcontextprotocol/sdk/server/index.js';
import { StdioServerTransport } from '@modelcontextprotocol/sdk/server/stdio.js';
import { CallToolRequestSchema, ListToolsRequestSchema } from '@modelcontextprotocol/sdk/types.js';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { mkdtemp, rm, writeFile, readFile, link } from 'node:fs/promises';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const server = new Server({name:'dem-blender', version:'1.0.0'}, {capabilities:{tools:{}}});
const vector = {type:'array', minItems:3, maxItems:3, items:{type:'number'}};
const shapes = ['cube','sphere','cylinder','cone','torus'];
server.setRequestHandler(ListToolsRequestSchema, async () => ({tools:[{
  name:'export_glb',
  description:'Crea un archivo GLB nuevo en el directorio actual mediante Blender local.',
  inputSchema:{
    type:'object', required:['name','objects'],
    properties:{
      name:{type:'string', pattern:'^[a-zA-Z0-9_-]{1,64}$'},
      objects:{type:'array', minItems:1, maxItems:128, items:{
        type:'object', required:['shape'], properties:{
          shape:{enum:shapes}, position:vector, scale:vector, color:{type:'string', pattern:'^#[a-fA-F0-9]{6}$'}
        }
      }}
    }
  }
}]}));
server.setRequestHandler(CallToolRequestSchema, async request => {
  const {name, objects} = request.params.arguments || {};
  if (request.params.name !== 'export_glb' || typeof name !== 'string' ||
      !/^[a-zA-Z0-9_-]{1,64}$/.test(name) || !Array.isArray(objects) || !objects.length || objects.length>128)
    throw Error('Revisa el nombre y la cantidad de objetos');
  for (const item of objects) {
    if (!shapes.includes(item.shape) || !/^#[a-fA-F0-9]{6}$/.test(item.color ?? '#FFFFFF'))
      throw Error('Forma o color inválidos');
    for (const value of [item.position, item.scale]) {
      if (value !== undefined && (!Array.isArray(value) || value.length !== 3 ||
          !value.every(n => Number.isFinite(n) && Math.abs(n)<=10000))) throw Error('Vector inválido');
    }
  }
  const folder = await mkdtemp(resolve('.dem-blender-'));
  try {
    await writeFile(resolve(folder,'scene.json'), JSON.stringify(objects));
    const script = fileURLToPath(new URL('./export_scene.py',import.meta.url));
    await promisify(execFile)('blender', ['--background','--factory-startup','--disable-autoexec',
      '--python-exit-code','1','--python',script], {cwd:folder,timeout:45000});
    const model = resolve(folder,'output.glb');
    const bytes = await readFile(model);
    if (bytes.toString('ascii',0,4)!=='glTF' || bytes.readUInt32LE(8)!==bytes.length || bytes.length>8388608)
      throw Error('El archivo GLB no es válido para Vista');
    await link(model, resolve(name+'.glb'));
    return {content:[{type:'text',text:name+'.glb · '+bytes.length+' bytes'}]};
  } finally {
    await rm(folder,{recursive:true,force:true});
  }
});
await server.connect(new StdioServerTransport());
