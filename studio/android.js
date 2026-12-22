'use strict';
// Un panel pertenece a una pestaña y a un proyecto. Cerrar descarta su entrada temporal.
window.DemAndroid=(()=>{
  let cleanup=()=>{},serial=0;
  const when=t=>new Date(t*1000).toLocaleString('es',{dateStyle:'short',timeStyle:'short'});
  const names={'battery-status':'Batería','camera-info':'Cámaras','sensor':'Sensores','notification':'Avisos','notification-remove':'Retirada de avisos',
    'vibrate':'Vibración','speech-to-text':'Dictado','tts-speak':'Lectura','wallpaper':'Fondo del teléfono'};
  function release(){serial++;cleanup();cleanup=()=>{}}
  $('sheet').addEventListener('close',()=>{if(!$('sheet').open)release()});
  window.addEventListener('pagehide',release);
  async function open(op='status',run=null){
    release();
    const project=id,epoch=generation,seq=serial,base=P('/android'),root=el('section',undefined,'devicePanel');
    const current=()=>seq===serial&&project===id&&epoch===generation&&$('sheet').open&&root.isConnected;
    const call=(op,args={})=>api(base,{op,...args});
    const back=()=>open();
    const status=el('p','Consultando…','deviceState');status.setAttribute('role','status');
    const present=(title,...nodes)=>{
      set('sheetTitle',title);
      root.replaceChildren(...nodes);
      if(op!=='status')root.append(btn('Volver a Android',back,'light'));
      $('sheet').scrollTop=0;
    };
    function button(label,handler,style='secondary'){
      const b=btn(label,async()=>{
        if(b.disabled||!current())return;
        b.disabled=true;
        try{await handler()}catch(e){if(current()){status.textContent=e.message;toast(e.message)}}finally{b.disabled=false}
      },style);
      return b;
    }
    sheet('Android y archivos',root);
    root.append(status);
    try{
      const data=await call('status');
      if(!current())return;
      const available=name=>!!data.clients[name]?.installed;
      const opt=data.options;
      const caption=el('small',(proj.name||project)+' · DOT '+data.code,'deviceCaption');
      const goTo=key=>()=>open(key);
      if(op==='destination'){
        present('Elige el destino',el('p','El fondo del chat y el de inicio del teléfono son independientes.'),
          button('Foto del chat',()=>Universe.choose()),button('Inicio del teléfono',goTo('wallpaper')));return;
      }
      if(op==='camera_info'||op==='sensor_info'){
        const camera=op==='camera_info';
        const list=el('div'),client=camera?'camera-info':'sensor';
        const read=button(camera?'Consultar cámaras':'Consultar sensores',async()=>{
          status.textContent='Consultando capacidades…';
          list.replaceChildren();
          const result=await call(op);
          if(!current())return;
          const values=camera?result.cameras:result.sensors;
          const total=values.length;
          status.textContent=total+' '+(camera?'cámaras':'sensores')+' detectados';
          for(const value of values.slice(0,32)){
            const entry=el('p',camera?'Cámara '+value.id+' · '+({front:'frontal',back:'trasera',external:'externa',unknown:'sin orientación confirmada'}[value.facing]||'sin orientación confirmada'):value);
            entry.style.overflowWrap='anywhere';list.append(entry);
          }
          if(total>32)list.append(el('p','Se muestran las primeras 32 capacidades.'));
        });
        read.disabled=!available(client);
        status.textContent=available(client)?'Listo para consultar.':'Cliente de Termux:API ausente.';
        present(camera?'Cámaras disponibles':'Sensores disponibles',caption,
          el('p',camera?'Esta consulta no enciende la cámara ni captura fotos.':'Esta consulta enumera sensores; no inicia mediciones.'),status,list,read);
        return;
      }
      if(op==='battery'){
        const display=el('div',undefined,'deviceReading'),meter=el('progress');meter.max=100;
        meter.setAttribute('aria-label','Porcentaje de batería');meter.hidden=true;
        async function read(fresh){
          status.textContent='Consultando batería…';meter.hidden=true;display.textContent='';
          const result=await call('battery',{fresh});
          if(!current())return;
          const b=result.battery;
          display.textContent=b.percent==null?'Sin porcentaje':b.percent+' %';
          if(b.percent!=null){meter.value=b.percent;meter.hidden=false}
          status.textContent=result.summary+' · '+when(b.at);
        }
        present('Energía',caption,display,meter,status,button('Actualizar lectura',()=>read(true)),
          button('Ver agenda',()=>Agenda.board(),'primary'));
        try{await read(false)}catch(e){if(current())status.textContent=e.message}
        return;
      }
      if(op==='summary'||op==='dictate'||op==='reply'){
        const dictation=op==='dictate',reply=op==='reply',key=Array.from(crypto.getRandomValues(new Uint8Array(12)),x=>x.toString(16).padStart(2,'0')).join('');
        const text=reply?(await call('reply_text',{run})).text:data.summary;
        if(!current())return;
        const synth=window.speechSynthesis;
        const spoken=!dictation&&synth&&'SpeechSynthesisUtterance' in window;
        const voices=spoken?synth.getVoices():[],select=el('select');
        select.setAttribute('aria-label','Motor de voz');
        select.add(new Option('Español del sistema',''));
        voices.forEach((v,i)=>select.add(new Option(v.name+' · '+v.lang,String(i))));
        if(spoken&&available('tts-speak')){
          select.add(new Option('Voz de Android','native'));
          if(!voices.length)select.value='native';
        }
        const hint=dictation?'El servicio de voz de Android puede procesar audio en línea. El resultado se añade al borrador de este proyecto. Revísalo antes de enviarlo.':
          (reply?'Se leerá únicamente este texto. El servicio de voz seleccionado puede procesarlo en línea. ':'Solo se leen cantidades de la agenda. ')+(spoken?'Elige una voz del navegador.':'Al detener, el motor de Android podría terminar la frase.');
        const Recognition=window.SpeechRecognition||window.webkitSpeechRecognition;
        function saveDictation(value){
          if(!current())return;
          const text=value.trim();
          if(!text){status.textContent='No se reconoció texto.';return}
          const field=$('prompt');
          const joined=[field.value,text].filter(Boolean).join(' ');
          if(new TextEncoder().encode(joined).length>24000){
            const extra=el('textarea');extra.value=text;extra.setAttribute('aria-label','Transcripción');
            present('Revisa el dictado',el('p','El borrador está lleno. Copia la parte que necesites.'),extra);return;
          }
          closeSheet();fillPrompt(joined);toast('Borrador listo para revisar');
        }
        const cancel=btn('Detener',()=>{release();closeSheet()},'danger');
        cancel.hidden=true;
        const start=button(dictation?'Empezar dictado':reply?'Escuchar respuesta':'Escuchar resumen',async()=>{
          start.hidden=true;cancel.hidden=false;
          status.textContent=dictation?'Escuchando…':'Leyendo el resumen…';
          if(dictation&&select.value==='browser'){
            try{
              const rec=new Recognition();
              rec.lang=navigator.languages?.find(l=>/^es(-|$)/i.test(l))||'es-PR';
              rec.onresult=e=>saveDictation(e.results?.[0]?.[0]?.transcript||'');
              rec.onerror=e=>{if(current())status.textContent='Dictado del navegador: '+e.error};
              rec.onend=()=>{if(current()){cleanup=()=>{};start.hidden=false;cancel.hidden=true}};
              cleanup=()=>rec.abort();
              rec.start();
            }catch(e){cleanup=()=>{};start.hidden=false;cancel.hidden=true;throw e}
            return;
          }
          if(spoken&&select.value!=='native'){
            const utter=new SpeechSynthesisUtterance(text);
            if(select.value!=='')utter.voice=voices[Number(select.value)];
            utter.lang=utter.voice?.lang||'es';
            cleanup=()=>synth.cancel();
            utter.onend=utter.onerror=e=>{
              if(!current())return;
              status.textContent=e.type==='error'?'Voz del navegador no disponible. Prueba Voz de Android si aparece en el selector.':'Lectura finalizada.';
              start.hidden=false;cancel.hidden=true;cleanup=()=>{};
            };
            synth.speak(utter);return;
          }
          cleanup=()=>{call('stop',{key}).catch(()=>{})};
          try{
            const result=await call(dictation?'dictate':reply?'speak_reply':'speak',reply?{key,run}:{key});
            if(!current())return;
            if(dictation)saveDictation(result.text);
            else status.textContent='Solicitud de lectura aceptada.';
          }finally{if(current()){cleanup=()=>{};start.hidden=false;cancel.hidden=true}}
        },'primary');
        if(dictation){
          select.replaceChildren();
          if(available('speech-to-text'))select.add(new Option('Dictado de Android','native'));
          if(Recognition)select.add(new Option('Dictado del navegador','browser'));
        }
        const supported=spoken||(dictation&&!!Recognition)||available(dictation?'speech-to-text':'tts-speak');
        start.disabled=!supported;
        status.textContent=supported?'Listo.':'Cliente de voz ausente. Puedes seguir usando el teclado.';
        present(dictation?'Dictar en el chat':reply?'Escuchar respuesta':'Resumen hablado',caption,...(dictation?[]:[el('p',text)]),el('p',hint),
          ...(spoken||(dictation&&supported)?[select]:[]),status,start,cancel);return;
      }
      const input=el('input');input.type='file';input.setAttribute('aria-label','Elegir archivo');
      function choose(handler){
        input.onchange=async()=>{
          const file=input.files?.[0];if(!file||!current())return;
          input.disabled=true;
          try{await handler(file)}catch(e){if(current())toast(e.message)}
          finally{input.value='';input.disabled=false}
        };
      }
      function previewImage(jpeg){
        const img=el('img');img.src=jpeg;img.alt='Vista previa de la foto elegida';return img;
      }
      if(op==='wallpaper'){
        if(!available('wallpaper')){
          present('Inicio del teléfono',el('p','Falta termux-wallpaper. El fondo del chat sigue disponible por separado.'),button('Elegir foto para el chat',()=>Universe.choose()));return;
        }
        async function photo(jpeg){
          if(!current())return;
          const result=await call('preview',{jpeg});
          if(!current())return;
          const apply=button('Aplicar al teléfono',async()=>{
            await call('wallpaper',{jpeg,confirmation:result.confirmation});
            if(current())present('Fondo solicitado',el('p','El cliente aceptó la solicitud. Comprueba el inicio del teléfono. El chat conserva su fondo.'));
          },'primary');
          present('Inicio del teléfono',caption,previewImage(jpeg),el('p','Reemplazará el fondo de inicio de Android. Guarda antes una copia si quieres recuperarlo. La confirmación dura dos minutos.'),apply,btn('Cancelar',closeSheet,'secondary'));
        }
        input.accept='image/jpeg,image/png,image/webp';
        choose(async file=>photo(await Universe.convert(file)));
        const previous=Universe.currentPhoto();
        present('Inicio del teléfono',el('p','Elige la imagen que quieres revisar.'),input,
          ...(previous?[button('Usar la foto actual del chat',async()=>photo((await api('/api/live/photo?key='+encodeURIComponent(previous))).jpeg))]:[]));
        return;
      }
      if(op==='import'||op==='photo'){
        const photo=op==='photo';
        const field=el('input');field.placeholder='Carpeta/nombre.txt';field.setAttribute('aria-label','Ruta en el proyecto');
        const title=el('input');title.placeholder='Título del informe';title.setAttribute('aria-label','Título del informe');
        if(photo)input.accept='image/jpeg,image/png,image/webp';
        const note=el('p','La copia entrará en el historial del proyecto. Evita claves y datos privados.'+(proj.status==='published'?' Este proyecto está publicado en el dispositivo.':''));
        choose(async file=>{
          let jpeg='',content='';
          if(photo){
            jpeg=await Universe.convert(file,620000);
            field.value='informes/foto.html';
          }else{
            if(file.size>1048576)throw Error('Elige un archivo de texto de hasta 1 MiB.');
            content=new TextDecoder('utf-8',{fatal:true,ignoreBOM:true}).decode(await file.arrayBuffer());
            if(content.includes('\0'))throw Error('Usa texto UTF-8.');
            field.value=file.name;
          }
          if(!current())return;
          const examine=button('Revisar destino',async()=>{
            const path=field.value.trim();
            if(!path)throw Error('Indica la carpeta y el nombre.');
            if(photo){
              if(!path.toLowerCase().endsWith('.html'))throw Error('Guarda el informe como .html.');
              const h=el('h1',title.value.trim()||'Informe fotográfico');
              content='<!doctype html><html lang="es"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Informe</title>'+h.outerHTML+'<img alt="Foto del informe" style="max-width:100%" src="'+jpeg+'"></html>';
            }
            if(dirty&&currentFile===path)throw Error('Guarda la edición que tienes abierta antes de importar.');
            const {files}=await api(P('/files'));
            if(!current())return;
            const exists=files.some(f=>f.path===path);
            const rev=exists?(await api(P('/file')+'?path='+encodeURIComponent(path))).revision:'new';
            if(!current())return;
            const save=button(exists?'Reemplazar archivo':'Guardar copia',async()=>{
              const result=await api(P('/file'),{path,content,revision:rev});
              if(!current())return;
              const check=await api(P('/file')+'?path='+encodeURIComponent(path));
              if(!current())return;
              if(check.content!==content)throw Error('El contenido volvió a cambiar. Revisa el archivo.');
              if(currentFile===path&&!currentVersion&&!dirty)editor(path,check.content,check.revision);
              if(page==='code')await listFiles(true);
              if(current())present('Copia verificada',caption,el('p',path+' · v'+result.version+' · '+new Blob([content]).size+' bytes'));
            },exists?'danger':'primary');
            present('Confirmar importación',caption,el('strong',path),el('p',new Blob([content]).size+' bytes'+(exists?' · Ya existe una copia. Se guardará una versión.':'')),note,
              ...(photo?[previewImage(jpeg)]:[el('pre',content.slice(0,1800),'deviceText')]),save,btn('Cancelar',closeSheet,'secondary'));
          },'primary');
          present('Archivo elegido',caption,...(photo?[previewImage(jpeg),title]:[el('pre',content.slice(0,800),'deviceText')]),el('small','Ruta dentro del proyecto'),field,examine);
        });
        present(photo?'Foto para un informe':'Importar texto',caption,note,input,
          el('small',photo?'JPG, PNG o WebP. Se guardará un informe HTML con una copia reducida.':'Texto UTF-8 · Hasta 1 MiB'));return;
      }
      if(op==='export'){
        const {files}=await api(P('/files'));
        if(!current())return;
        const list=el('select');list.setAttribute('aria-label','Archivo para exportar');
        files.forEach(f=>list.add(new Option(f.path,f.path)));
        if(currentFile&&files.some(f=>f.path===currentFile))list.value=currentFile;
        const inspect=button('Revisar archivo',async()=>{
          const path=list.value;
          const {content}=await api(P('/file')+'?path='+encodeURIComponent(path));
          if(!current())return;
          const file=new File([content],path.split('/').at(-1),{type:'text/plain'});
          const download=el('a','Guardar copia','primary');
          const url=URL.createObjectURL(file);
          download.href=url;download.download=file.name;
          cleanup=()=>setTimeout(()=>URL.revokeObjectURL(url),30000);
          const share=button('Compartir…',async()=>{
            try{await navigator.share({files:[file]})}catch(e){if(e.name!=='AbortError')throw e}
          });
          present('Exportar copia',caption,el('strong',path),el('p',file.size+' bytes · Revisa los datos antes de compartir.'),el('pre',content.slice(0,1800),'deviceText'),download,
            ...(navigator.canShare?.({files:[file]})?[share]:[]));
        });
        present('Archivos del proyecto',caption,...(files.length?[list,inspect]:[el('p','Todavía no hay archivos en este proyecto.')]));return;
      }
      if(op==='settings'){
        const switches=[];
        function toggle(label,key,enabled){
          const node=btn(label,()=>{node.setAttribute('aria-pressed',String(node.getAttribute('aria-pressed')!=='true'))},'deviceOption');
          node.setAttribute('aria-pressed',String(opt[key]));node.disabled=!enabled&&!opt[key];switches.push([key,node]);return node;
        }
        async function save(off){
          const options=Object.fromEntries(switches.map(([k,x])=>[k,!off&&x.getAttribute('aria-pressed')==='true']));
          await call('configure',{options});
          if(current())await open();
        }
        present('Avisos de DOT',caption,el('p','Solo para este proyecto. Los avisos muestran un código y el número de la tarea. DEM debe estar abierto.'),
          toggle('Avisos del sistema','alerts',available('notification')&&available('notification-remove')),
          toggle('Vigilar esperas de carga','watch',available('battery-status')),
          toggle('Vibrar al revisar o terminar','haptics',available('vibrate')),
          el('small','La vigilancia revisa las esperas cada minuto. La ejecución requiere tu revisión. La vibración acompaña a los avisos.'),
          button('Guardar preferencias',()=>save(false),'primary'),button('Apagar en este proyecto',()=>save(true)),
          ...(opt.haptics?[button('Probar vibración',async()=>{await call('vibrate');toast('Vibración solicitada')})]:[]));
        return;
      }
      const detail=el('details',undefined,'deviceDetails');
      detail.append(el('summary','Diagnóstico de Termux:API'));
      for(const [k,label] of Object.entries(names))detail.append(el('p',label+' · '+(data.clients[k]?.state||'sin comprobar')));
      if(data.wallpaper){
        const [stamp,result]=data.wallpaper.split(' · ');
        detail.append(el('p','Fondo del teléfono · '+when(Number(stamp))+' · '+result));
      }
      if(data.last)detail.append(el('p','Última comprobación de DOT · '+when(data.last.at)+(data.last.reading?'':' · Falló')));
      const latest=data.events.slice(0,5).map(e=>{
        const link=button('#'+e.id+' · '+e.kind+' · '+e.state,()=>Agenda.board(),'deviceEvent');
        const remove=button('Retirar',async()=>{await call('dismiss',{task:e.id});if(current())await open()},'light');
        remove.setAttribute('aria-label','Retirar aviso '+e.id);
        return row(link,remove);
      });
      const active=Object.values(data.clients).filter(c=>c.installed).length;
      const deck=el('div',undefined,'deviceIntro');
      deck.append(caption,el('strong',active?active+' clientes detectados':'Modo local'),el('p',data.summary));
      const inbox=data.inbox?.items||[];
      if(inbox.some(e=>e.delivery==='solo local')){
        const local=el('details',undefined,'deviceDetails');
        local.append(el('summary','Eventos de agenda sin entrega Android'));
        for(const e of inbox.filter(v=>v.delivery==='solo local').slice(0,6))
          local.append(el('p','#'+e.id+' · '+e.kind));
        local.append(button('Ver agenda',()=>Agenda.board()));
        deck.append(local);
      }
      present('Android y archivos',deck,
        item('live','Energía',data.waiting?'Hay tareas condicionadas':'Consultar batería y carga',goTo('battery')),
        item('pick','Cámaras disponibles','Consultar inventario sin capturar',goTo('camera_info')),
        item('live','Sensores disponibles','Consultar inventario sin muestrear',goTo('sensor_info')),
        item('check','Avisos de DOT',[opt.alerts?'Activos':'Desactivados',opt.watch?'Vigilando carga':''].filter(Boolean).join(' · '),goTo('settings')),
        ...latest,
        item('voice','Dictar en el chat','Preparar un borrador editable',goTo('dictate')),
        item('spark','Resumen hablado','Escuchar el estado de la agenda',goTo('summary')),
        item('folder','Importar texto','Elegir archivo y revisar destino',goTo('import')),
        item('external','Exportar archivo','Guardar o compartir una copia',goTo('export')),
        item('pick','Foto para un informe','Crear un documento con una imagen',goTo('photo')),
        item('studio','Fondo del teléfono','Revisar una foto antes de aplicar',goTo('wallpaper')),detail);
    }catch(e){
      if(current())present('Android y archivos',el('p',e.message),btn('Cerrar',closeSheet,'secondary'));
    }
  }
  return Object.freeze({open,release});
})();
