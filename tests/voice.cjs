// Pruebas de la máquina de turnos sin micrófono ni proveedor.
const {test}=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const js=fs.readFileSync(require.resolve('../studio/studio.js'),'utf8');
const unit=js.slice(js.indexOf('function liveConversation(host)'),js.indexOf("if(!demo&&$('send'))"));
function create(overrides={}){
  const messages=[],spoken=[],errors=[],states=[],recs=[],timers=new Map();
  let key=0;
  const sim={setTimeout(fn,ms){timers.set(++key,{fn,ms});return key},clearTimeout(id){timers.delete(id)}};
  const build=vm.runInNewContext(unit+'\nliveConversation;',sim);
  const host={
    visible:()=>true,ready:()=>true,project:()=>'demo',client:()=>'tab',lang:'es-PR',
    Recognition:class {
      start(){recs.push(this)} stop(){this.stopped=true} abort(){this.aborted=true}
    },
    last:()=>messages.at(-1),
    submit:async text=>{messages.push({prompt:text,id:String(messages.length+1),status:'planning',client:'tab'});return true},
    Utterance:class {constructor(text){this.text=text}},
    synth:{speak(u){spoken.push(u)},cancel(){this.cancelled=true}},
    notice:s=>errors.push(s),display:s=>states.push(s),...overrides
  };
  const voice=build(host);
  function result(text,rec=recs.at(-1),final=true){
    const part=[{transcript:text}];
    part.isFinal=final;
    rec.onresult({results:[part]});
  }
  async function say(text){
    const rec=recs.at(-1);
    result(text,rec); rec.onend(); await Promise.resolve();
  }
  function finish(reply='Te escucho',status='done'){
    Object.assign(messages.at(-1),{reply,status});voice.update()
  }
  function tick(ms){for(const [k,v] of timers)if(v.ms===ms){timers.delete(k);v.fn();break}}
  return {host,messages,spoken,errors,states,recs,voice,result,say,finish,tick,timers};
}

test('no pide micrófono sin tocar, una frase produce un solo envío y no hay eco',async()=>{
  const c=create();
  assert.equal(c.recs.length,0);
  c.voice.toggle();
  const first=c.recs[0];
  assert.equal(first.lang,'es-PR');
  c.result('parcial',first,false);assert.equal(first.stopped,undefined);
  c.result('hola');c.result('hola');assert.ok(first.stopped);
  assert.equal(c.messages.length,0);
  first.onend();first.onend();await Promise.resolve();
  assert.deepEqual(c.messages.map(r=>r.prompt),['hola']);
  c.finish('Hola');c.voice.update();
  assert.equal(c.spoken.length,1);
  assert.equal(c.spoken[0].text,'Hola');
  assert.equal(c.recs.length,1);
  c.spoken[0].onend();c.tick(350);
  assert.equal(c.recs.length,2);
  await c.say('Otra consulta');c.finish('¿De qué color?','waiting');
  assert.equal(c.spoken.length,2);
  c.voice.stop();assert.ok(c.host.synth.cancelled);
  c.spoken[1].onend();c.tick(350);
  assert.equal(c.recs.length,2);
});

test('un borrador, una aprobación o la vista oculta bloquean el inicio',()=>{
  for(const opt of [{ready:()=>false},{visible:()=>false},{Recognition:null},{synth:null}]){
    const c=create(opt);c.voice.toggle();
    assert.equal(c.recs.length,0);
    assert.equal(c.errors.length,1);
  }
});

test('descarta dictados tardíos, denegaciones, silencio y comandos',async()=>{
  for(const event of ['no-speech','not-allowed','audio-capture','network','switch','hidden','stop','timeout']){
    const c=create();c.voice.toggle();
    const rec=c.recs[0];
    if(event==='switch')c.host.project=()=>'otro';
    else if(event==='hidden')c.host.visible=()=>false;
    else if(event==='stop')c.voice.stop();
    else if(event==='timeout')c.tick(45000);
    else rec.onerror({error:event});
    c.result('eco',rec);rec.onend();
    assert.equal(c.messages.length,0,event);
    assert.equal(c.timers.size,0,event);
    assert.equal(c.states.at(-1),'',event);
  }
  for(const msg of [':approve 123','detén el modo de voz','apaga live mode','']){
    const c=create();c.voice.toggle();
    await c.say(msg);assert.equal(c.messages.length,0,msg);
  }
});

test('una respuesta ajena, un fallo o una propuesta pendiente no se leen ni se aprueban',async()=>{
  for(const status of ['pending','failed','stopped','partial','interrupted','other']){
    const c=create();c.voice.toggle();await c.say('crea una nota');
    if(status==='other')c.host.client=()=>'nueva';
    c.finish('Secreto',status==='other'?'done':status);
    assert.equal(c.spoken.length,0,status);
    assert.equal(c.states.at(-1),'',status);
    assert.equal(c.timers.size,0,status);
    assert.equal(c.messages.length,1,status);
  }
});

test('interrumpir una petición no reactiva el audio al completarse',async()=>{
  let complete;
  const c=create({submit:()=>new Promise(r=>{complete=r})});
  c.voice.toggle();await c.say('hola');c.voice.stop();
  c.messages.push({id:'1',status:'done',client:'tab',prompt:'hola',reply:'Tarde'});
  complete(true);await Promise.resolve();c.voice.update();
  assert.equal(c.spoken.length,0);assert.equal(c.timers.size,0);
});

test('dos turnos iguales usan identificadores distintos y se omiten enlaces y código',async()=>{
  const c=create();c.voice.toggle();
  for(let i=0;i<2;i++){
    await c.say('sigue');
    c.finish('Mira https://demo.example/privado y ```js\nclave()\n```');
    assert.doesNotMatch(c.spoken[i].text,/privado|clave/);
    c.spoken[i].onend();c.tick(350);
  }
  assert.deepEqual(c.messages.map(r=>r.id),['1','2']);
});


test('sin voz Web, abre el panel de dictado sin activar micrófono ni enviar',()=>{
  let opened=0;
  const c=create({Recognition:null,nativeFallback:()=>opened++});
  c.voice.toggle();
  assert.equal(opened,1);
  assert.equal(c.recs.length,0);
  assert.equal(c.messages.length,0);
  c.host.visible=()=>false;
  c.voice.toggle();
  assert.equal(opened,1);
});
