'use strict';
// El código de cada componente es un módulo ES editable. El navegador importa la
// versión probada por su huella. Ni las pruebas ni la vista previa ejecutan Bash.
window.DemRuntime=(()=>{
  const entries=new Map(),cache=new Map();
  let watching=false,fixing=false;
  const issue=(name,message)=>new Error(name+' · '+message);
  function remove(item){
    item.controller.abort();
    try{item.dispose?.()}catch(err){if(!demo)toast(err.message)}
    if(item.marker?.isConnected)item.marker.replaceWith(item.anchor);
    item.root.remove();item.style?.remove();entries.delete(item.name);
  }
  function memory(name){
    const prefix='dem.module.'+name+'.';
    return Object.freeze({
      get(key){
        const k=prefix+key;
        if(cache.has(k))return cache.get(k);
        if(!demo)try{return JSON.parse(localStorage.getItem(k))}catch{}
        return null;
      },
      set(key,value){
        const k=prefix+key;
        cache.set(k,value);
        if(!demo)try{localStorage.setItem(k,JSON.stringify(value))}catch{toast('Estado temporal en esta pestaña')}
      }
    });
  }
  function insert(item){
    const {root,anchor,mod}=item;
    if(mod.placement==='replace'){
      item.marker=document.createComment('DEM '+item.name);
      anchor.replaceWith(item.marker,root);
    }else anchor[mod.placement](root);
  }
  function collect(){
    if(fixing||!entries.size)return;
    for(const item of [...entries.values()]){
      if(item.root.isConnected)continue;
      if(item.marker?.isConnected){item.marker.after(item.root);continue}
      const anchor=document.querySelector(item.mod.target);
      if(!anchor)continue;
      if(anchor===item.anchor){insert(item);continue}
      else {
        remove(item);
        try{mount(item.name,item.mod,item.version,anchor)}catch(e){toast(e.message)}
      }
    }
  }
  function mount(name,mod,version,anchor){
    if(typeof mod.mount!=='function'||!['before','after','append','prepend','replace'].includes(mod.placement))throw issue(name,'Falta mount o la posición');
    const root=document.createElement('div'),controller=new AbortController(),events=[];
    root.dataset.demModule=name;
    const item={name,mod,version,root,anchor,controller,events};
    try{
      insert(item);
      if(mod.css){
        const style=item.style=document.createElement('style');
        style.textContent=mod.css.replaceAll(':host','[data-dem-module="'+name+'"]');
        document.head.append(style);
      }
      const request=(type,value)=>{
        if(demo){events.push({type,value});return Promise.resolve()}
        if(type==='navigate')return go(value);
        if(active||pending||sending||attachment||$('prompt').value.trim())return toast('Hay una tarea, revisión o borrador pendiente.');
        return submit(type==='run'?':run '+value:String(value)).catch(e=>toast(e.message));
      };
      const ui=demo?new Proxy({}, {get:(_,type)=>type==='inspect'?()=>({}):(...args)=>request(type,args.length===1?args[0]:args)}):window.DEM.ui;
      item.dispose=mod.mount({root,anchor,ui,signal:controller.signal,preview:demo,notify:demo?value=>events.push({type:'notify',value}):toast,state:memory(name),navigate:view=>request('navigate',view),ask:text=>request('ask',text),run:command=>request('run',command)});
      if(item.dispose!=null&&typeof item.dispose!=='function')throw issue(name,'mount debe ser síncrono y devolver una función de limpieza o nada.');
      if(!root.isConnected)throw issue(name,'No se pudo montar el componente');
      entries.set(name,item);
    }catch(e){remove(item);throw e}
  }
  function attach(rows){
    let todo=rows.filter(([name])=>!entries.has(name));
    while(todo.length){
      const pending=[];
      for(const row of todo){
        const [name,mod,version]=row;
        if(!mod.target)throw issue(name,'Falta un selector CSS');
        const matches=document.querySelectorAll(mod.target);
        if(matches.length>1)throw issue(name,'Selector ambiguo · '+mod.target);
        if(!matches.length){pending.push(row);continue}
        mount(name,mod,version,matches[0]);
      }
      if(pending.length===todo.length)throw issue(pending[0][0],'No se encontró '+pending[0][1].target);
      todo=pending;
    }
  }
  function load(rows){
    const prior=[...entries.values()].map(i=>[i.name,i.mod,i.version]);
    fixing=true;
    try{
      const next=new Map(rows.map(([name,_,hash])=>[name,hash]));
      for(const item of [...entries.values()].reverse())if(item.version!==next.get(item.name)||!item.root.isConnected)remove(item);
      for(const item of [...entries.values()])if(!item.root.isConnected)remove(item);
      attach(rows);
      if(!watching){
        watching=true;
        new MutationObserver(collect).observe(document.body,{childList:true,subtree:true});
      }
    }catch(e){
      for(const item of [...entries.values()].reverse())remove(item);
      attach(prior);throw e;
    }finally{fixing=false}
  }
  function faults(){
    const failures=[];
    for(const {name,root,mod,anchor,marker} of entries.values()){
      const valid=mod.placement==='replace'?marker?.isConnected:
        ['before','after'].includes(mod.placement)?anchor.parentNode===root.parentNode &&
          !!(root.compareDocumentPosition(anchor)&(mod.placement==='before'?Node.DOCUMENT_POSITION_FOLLOWING:Node.DOCUMENT_POSITION_PRECEDING)):root.parentNode===anchor;
      if(!root.isConnected||!valid){failures.push(name+' · destino perdido');continue}
      if(root.getClientRects().length){
        const rect=root.getBoundingClientRect();
        if(rect.left< -2||rect.right>innerWidth+2)failures.push(name+' · componente fuera de pantalla');
      }
    }
    return failures.slice(0,6);
  }
  // Solo en el documento temporal. Reinicia el estado después de la prueba externa.
  async function exercise(fn){
    if(!inLab||!demo)throw Error('Se requiere el laboratorio');
    const rows=[...entries.values()].map(i=>[i.name,i.mod,i.version]);
    fixing=true;
    try{
      await fn(name=>{
        const item=entries.get(name);
        if(item)return {root:item.root,events:item.events,anchor:item.anchor,placement:item.mod.placement,target:item.mod.target}
      });
    }finally{
      try{
        for(const item of [...entries.values()].reverse())remove(item);
        cache.clear();attach(rows);
      }finally{fixing=false}
    }
  }
  async function test(){
    if(!inLab)return;
    for(const {name,root,anchor,events,mod} of entries.values()){
      const assert=(ok,message)=>{if(!ok)throw issue(name,message||'Falló el ensayo')};
      if(typeof mod.test==='function')await mod.test({root,anchor,events,assert});
      assert(root.isConnected,'El módulo se desconectó tras la prueba');
    }
  }
  function inventory(){
    const selectors=['header','header .right','.composer','.composer > .row','.dock','.starters','#terminal .bar','#code .bar','#memory .bar','#preview .bar','#memory .scroll'];
    for(const [name] of entries)selectors.push('[data-dem-module="'+name+'"]');
    for(const el of document.querySelectorAll('header [id],main [id],nav [data-page]')){
      if(el.closest('#history, .review, #console, #pins, #fileList, #matches'))continue;
      if(el.dataset.page)selectors.push('#nav [data-page="'+el.dataset.page+'"]');
      else if(/^[a-zA-Z][a-zA-Z0-9_-]{0,50}$/.test(el.id))selectors.push('#'+el.id);
      if(selectors.length>=210)break;
    }
    return selectors;
  }
  return Object.freeze({load,test,exercise,inventory,faults,names:()=>[...entries.keys()]});
})();
