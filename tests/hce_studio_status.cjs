const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const input = fs.readFileSync('studio/studio.js', 'utf8');
const start = input.indexOf('function hceStatusRows');
const stop = input.indexOf("$('settings').onclick=settings", start);
assert(start >= 0 && stop > start);
let calls=[], rendered;
const context = vm.createContext({
  preview: false, demo: false, id: 'principal', info: {}, proj: {name:'Principal'},
  DemRelease:{label:()=> 'DEM'},
  item:(icon,label)=> ({tag:'button',text:label}), el:(tag,text)=> ({tag,text}),
  api: async (path, body) => { calls.push([path,body]); return context.fixture; },
  sheet:(title,...nodes)=> { rendered={title,nodes}; },
  settingsModules:{hidden:true}, Missions:{open(){}}, closeSheet(){},
  modelSetup(){}, projectOptions(){}, help(){},
});
vm.runInContext(input.slice(start,stop),context);
const eligible={schema:1,routing:'eligible',local_only:true,available_mib:911,
  s1:'qualified_at_launch',s2:'managed',local_reserve:'sufficient',s1_reserve:'below_reserve',
  // Unknown fields, even if supplied by server, are ignored.
  gateway_preferred:'deepseek-ai/DeepSeek-V4.1-Flash', gateway_preferred_state:'zero_cost_not_proven',gateway_openrouter_state:'explicit_context_opt_in_required',credentialLike:'ignore-me',endpoint:'http://never-contact.test'};
const defaults={version:'1',uptime:0,rss_kb:1,tasks:0,providers:[]};
const render=async(flags={})=>{
  calls=[]; rendered=null; context.fixture={...defaults,hce:{...eligible,...flags}};
  await context.settings();
  assert.equal(rendered.title,'Ajustes');
  return rendered.nodes.filter(n=>n.tag!=='button').map(n=>n.text).join('\n');
};
(async()=>{
  let text=await render();
  assert.deepEqual(calls,[['/api/info',undefined]]);
  assert.match(text,/Solo proveedores locales por política/);
  assert.match(text,/911 MiB/);
  assert.match(text,/S1: calibración aceptada al iniciar · por debajo/);
  assert.match(text,/S2: inicio administrado, sin selección automática acreditada/);
  assert.match(text,/No comprueba que los modelos respondan/);
  assert.match(text,/DeepSeek-V4.1-Flash · costo cero no acreditado/);
  assert.match(text,/OpenRouter: contexto no autorizado/);
  assert.doesNotMatch(text,/never-contact|ignore-me/);
  text=await render({available_mib:null,s1:'configured',s1_reserve:'unknown'});
  assert.match(text,/RAM disponible del sistema: sin lectura/);
  assert.match(text,/sin calibración acreditada/);
  assert.match(text,/reserva de RAM sin lectura/);
  text=await render({routing:'explicit_mode'});
  assert.match(text,/No interviene/);
  assert.doesNotMatch(text,/calibración aceptada/);
  text=await render({routing:'disabled',local_only:false});
  assert.match(text,/desactivado/);
  assert.doesNotMatch(text,/Solo proveedores locales/);
  text=await render({schema:2});
  assert.doesNotMatch(text,/Estado de los modelos/);
  context.demo=true; calls=[];context.info={...defaults,hce:eligible};
  await context.settings();
  assert.deepEqual(calls,[]);
  assert(!rendered.nodes.some(n=>n.text==='Estado de los modelos'));
  assert.equal(context.hceStatusRows(eligible,true)[0], 'Modelos en pausa por protección');
  console.log('PASS: Studio status fixtures; existing GET only, explicit/off/demo, unknown RAM, calibration provenance, no secret or endpoint fields');
})().catch(e=>{ console.error(e);process.exitCode=1; });
