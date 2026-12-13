'use strict';
// Motor de fondos de Studio. El paisaje se dibuja una vez, el movimiento en otra capa.
window.Universe=(()=>{
 const layer=el('div');layer.id='universe';layer.hidden=true;layer.setAttribute('aria-hidden','true');
 const art=el('canvas'),fx=el('canvas');art.id='wallArt';fx.id='wallMotion';
 layer.append(art,fx);document.body.prepend(layer);
 const themes={none:'Sin fondo',rainbow:'Arcoíris',aurora:'Aurora',cosmos:'Galaxia',eclipse:'Eclipse',ocean:'Océano',dunes:'Dunas',grid:'Órbita'};
 const effects={none:'Sin efecto',stars:'Estrellas',meteors:'Estrellas fugaces',particles:'Partículas',network:'Constelaciones',rain:'Lluvia',snow:'Nieve',matrix:'Matrix'};
 const palettes={
   rainbow:['#060d29','#282758','#784494','#ed93a2','#373373','#080b24'],
   aurora:['#030814','#082036','#105766','#5eccad','#071427','#020916'],
   cosmos:['#050613','#181243','#50257b','#a35098','#150f31','#060519'],
   eclipse:['#080711','#281624','#783633','#fc8147','#2a1724','#0d0a14'],
   ocean:['#03091c','#14275d','#427db5','#e09886','#0f2e56','#050d21'],
   dunes:['#191127','#702638','#dc6743','#ffc782','#7a2a34','#180e22'],
   grid:['#070518','#210e40','#5a196a','#ff4a9b','#160b32','#06051a']
 };
 const reduceFX=matchMedia('(prefers-reduced-motion: reduce)');
 let current=null,still='',epoch=0,animation=0,resizeWait,photoKey='',photoImage=null,signature='';
 const tau=2*Math.PI;
 function rng(seed){return ()=>((seed=Math.imul(seed,1664525)+1013904223>>>0)/4294967296)}
 function size(canvas,w,h,cap){
   const dpr=Math.min(devicePixelRatio||1,cap,Math.sqrt(2300000/(w*h)));
   canvas.width=Math.round(w*dpr);canvas.height=Math.round(h*dpr);
   const g=canvas.getContext('2d');g.setTransform(dpr,0,0,dpr,0,0);return g;
 }
 function paint(c,kind,w,h,photo){
   const g=size(c,w,h,2),rand=rng(3233);
   if(kind==='none')return;
   if(photo){
      const s=Math.max(w/photo.width,h/photo.height);
      g.drawImage(photo,(w-s*photo.width)/2,(h-s*photo.height)/2,photo.width*s,photo.height*s);
      return;
   }
   if(kind.startsWith('blend:')){
     const [,a,b]=kind.split(':'),ramp=g.createLinearGradient(0,0,w,h);ramp.addColorStop(0,a);ramp.addColorStop(1,b);g.fillStyle=ramp;g.fillRect(0,0,w,h);return;
   }
   if(kind.startsWith('#')){g.fillStyle=kind;g.fillRect(0,0,w,h);return}
   const colors=palettes[kind];if(!colors)throw Error('El fondo solicitado aún no está disponible en esta interfaz.');
   const wide=w>h*1.1,horizon=h*.64,R=Math.min(w,h),x0=w*(wide?.74:.70),y0=h*.29;
   const sky=g.createLinearGradient(0,0,0,h);
   [0,.26,.52,.64,.69,1].forEach((at,i)=>sky.addColorStop(at,colors[i]));
   g.fillStyle=sky;g.fillRect(0,0,w,h);
   function glow(x,y,r,color,strength=1){
     const a=g.createRadialGradient(x,y,0,x,y,r);
     a.addColorStop(0,color);a.addColorStop(1,color+'00');
     g.globalAlpha=strength;g.fillStyle=a;g.fillRect(x-r,y-r,2*r,2*r);g.globalAlpha=1;
   }
   function circle(x,y,r,color){g.fillStyle=color;g.beginPath();g.arc(x,y,r,0,tau);g.fill()}
   if(kind==='rainbow'){
     // El arco es parte del lienzo estático. La capa de estrellas sigue siendo independiente.
     glow(w*.23,h*.47,R*.54,'#f486ba',.45);
     glow(w*.83,h*.53,R*.58,'#76c3ff',.42);
     g.save();
     g.translate(w*.5,h*.70);
     g.scale(w*.56,h*.49);
     const arc=g.createRadialGradient(0,0,0,0,0,1.18);
     for(const [r,c] of [[.46,'#7f53ff00'],[.71,'#a568ff70'],[.75,'#ba6bff'],
         [.79,'#5267ff'],[.83,'#22d9ff'],[.87,'#3bf49e'],[.91,'#ffe95c'],
         [.95,'#ff963b'],[.99,'#ff435f'],[1.01,'#ff6276c0'],[1.06,'#ff738034'],[1.18,'#ff738000']]){
       arc.addColorStop(r/1.18,c);
     }
     g.fillStyle=arc;g.fillRect(-1.2,-1.2,2.4,1.2);
     g.restore();
     // Bruma iluminada en las dos laderas.
     for(let i=0;i<52;i++){
       const x=rand()*.34;
       glow((i%2?x:1-x)*w,h*(.52+x*.3+rand()*.07),R*(.04+.16*rand()),i%3?'#ffd5e8':'#ffe4ad',.26);
     }
   }
   if(kind==='cosmos'||kind==='aurora'){
     g.globalCompositeOperation='screen';
     for(let i=0;i<36;i++){
        const t=rand(),x=t*w,y=h*(.60-.53*t+.10*Math.sin(5*t)+rand()*.12);
        glow(x,y,R*(.08+.34*rand()),kind==='cosmos'?(i%3===0?'#7354ff':'#b52492'):'#007980',.08+rand()*.18)
     }
     if(kind==='aurora'){
       for(let k=0;k<3;k++){
         const n=Math.min(650,w),dx=w/n;
         for(let j=0;j<n;j++){
           const f=j/n;
           const y=h*(.32+k*.11+.12*Math.sin(f*5.8+k*.72)+.024*Math.cos(16*f+k*2));
           const tall=h*(.15+.24*rand());
           const a=g.createLinearGradient(0,y-tall,0,y+4);
           a.addColorStop(0,'#a28cff00');a.addColorStop(.44,k===1?'#6587ff33':'#2684b914');a.addColorStop(.92,k===1?'#56aaff45':'#19ffa988');a.addColorStop(1,'#20dfc500');
           g.fillStyle=a;g.globalAlpha=.35+rand()*.6;g.fillRect(j*dx,y-tall,dx+.3,tall+5);
         }
       }
     }
     g.globalAlpha=1;g.globalCompositeOperation='source-over';
   }
   for(let i=0;i<Math.min(1800,w*h/520);i++){
     const x=rand()*w,y=rand()*h*.6,r=.2+rand()**6*1.25;
     g.globalAlpha=(.25+rand()*.72)*(1-y/h);circle(x,y,r,'#effdff');
     if(r>1.34){g.fillRect(x-3,y-.28,6,.56);g.fillRect(x-.28,y-3,.56,6)}
   }
   g.globalAlpha=1;
   if(kind==='cosmos'||kind==='eclipse'){
     const r=R*(kind==='cosmos'?.13:.23);
     const x=kind==='cosmos'?x0:w*(wide?.74:.46),y=kind==='cosmos'?h*.165:y0;
     const bright=kind==='cosmos'?'#d1bfff':'#ff8c40';
     glow(x,y,r*2.08,bright,.86);glow(x,y,r*1.32,bright,.95);
     const shade=g.createRadialGradient(x+r*.42,y+r*.45,0,x+r*.37,y+r*.3,r*1.43);
     shade.addColorStop(0,'#070718');shade.addColorStop(.76,kind==='cosmos'?'#241c52':'#140e18');shade.addColorStop(.9,kind==='cosmos'?'#9c78e6':'#391626');shade.addColorStop(1,bright);
     circle(x,y,r+1.55,bright);circle(x+.6,y+1,r,shade);
     if(kind==='cosmos'){
       g.save();g.translate(x,y);g.rotate(-.35);
       for(let k=0;k<20;k++){
         g.beginPath();g.ellipse(0,0,r*(1.5+k*.032),r*(.16+k*.008),0,-.38,Math.PI+.38);
         g.strokeStyle=k%3===0?'#ffe1ffbd':'#d989fa59';g.lineWidth=k%3===0?.62:.35;g.stroke();
       }
       g.restore();
     }else glow(x-r*.66,y-r*.75,r*.36,'#ffdf98',1);
   }else if(kind!=='aurora'&&kind!=='rainbow'){
      const y=h*(kind==='grid'?.49:.55),x=w*(wide?.71:.29),r=R*(kind==='grid'?.18:.109);
      glow(x,y,r*2.5,'#ffe28c',.48);circle(x,y,r,'#ffe5b4');
      if(kind==='grid')for(let i=0;i<9;i++){g.fillStyle='#cf327a';g.fillRect(x-r,y+r*i*.12,2*r,1+i*.55)}
   }
   if(kind==='ocean'||kind==='grid'){
      g.fillStyle=colors[5];g.fillRect(0,horizon,w,h);
      if(kind==='ocean'){
        const x=w*(wide?.71:.29);
        for(let j=0;j<1700;j++){
          let f=rand(),left=rand()*w;
          g.fillStyle=Math.abs(left-x)<w*(f+.25)*.24*rand()?'#ffb58d':'#4971b0';
          g.globalAlpha=(.12+.68*rand())*(1-f*.8);
          g.fillRect(left,horizon+f*.36*h,(.03+.04*f)*w*rand(),.5+rand()*1.8)
        }
        g.globalAlpha=1;
      }else{
        g.strokeStyle='#db54ff94';g.lineWidth=.9;g.beginPath();
        for(let j=-28;j<=28;j++){g.moveTo(w*.5+j*w*.035,horizon);g.lineTo(w*.5+j*w*.20,h)}
        for(let j=0;j<=14;j++){const y=horizon+.36*h*(j/14)**2;g.moveTo(0,y);g.lineTo(w,y)}
        g.stroke();
      }
   }else{
      for(let k=0;k<6;k++){
        const y=h*((kind==='rainbow'?.63:.57)+k*.067+.03*rand());
        g.beginPath();g.moveTo(0,h);
        for(let x=0;x<=w+2;x+=2){
          const f=x/w,angle=f*(wide?9:6)+k*2.5;
          const ridge=kind==='dunes'?Math.sin(angle)*.067:Math.sin(angle)*.047+.026*Math.cos(angle*2.57)+.012*Math.sin(angle*8.3)+.007*rand();
          g.lineTo(x,y+h*ridge);
        }
        g.lineTo(w,h);g.closePath();
        const ridge=g.createLinearGradient(0,y-h*.08,0,y+h*.14);
        ridge.addColorStop(0,k<2?colors[2]:colors[4]);ridge.addColorStop(1,colors[5]);g.fillStyle=ridge;g.fill();
        g.fillStyle='rgba(3,4,14,'+k*.12+')';g.fill();
      }
   }
   for(let i=0;i<Math.min(11000,w*h/31);i++){g.fillStyle=i%2?'#ffffff0b':'#0104121c';g.fillRect(rand()*w,rand()*h,1,1)}
 }
 function move(scene,motion){
    cancelAnimationFrame(animation);
    const kind=scene.effect,w=innerWidth,h=innerHeight,intensity=scene.intensity/100;
    fx.hidden=kind==='none'||!intensity;
    if(fx.hidden||document.hidden||!w||!h)return;
    const g=size(fx,w,h,1.4),rand=rng(765);
    const count=Math.max(14,Math.floor(Math.min(kind==='network'?78:210,w*h/2700+18)*intensity));
    const items=Array.from({length:count},()=>[rand(),rand(),rand(),rand()]);
    const animate=motion!==false&&!reduceFX.matches;
    let last=-100;
    function frame(ms){
      if(animate)animation=requestAnimationFrame(frame);
      if(ms-last<39)return;
      last=ms;
      const t=ms/1000;
      g.clearRect(0,0,w,h);
      g.fillStyle=g.strokeStyle=scene.tint;
      g.lineWidth=1;
      if(kind==='matrix'){
        g.font='14px monospace';
        for(let i=0;i<w/19;i++){
          const x=i*19,mark=items[i%items.length],y=(mark[0]*h+t*(55+mark[1]*66))%(h+265);
          for(let j=0;j<16;j++){
            g.globalAlpha=(1-j/16)*intensity*.85;g.fillStyle=j?scene.tint:'#ffffff';
            g.fillText('01DEM+×<>/λ∆'[(i+Math.floor(t*4)+j*3)%12],x,y-j*17);
          }
        }
        return;
      }
      const points=[];
      for(const [a,b,c,d] of items){
        let x=a*w,y=b*h,alpha=.38+.57*Math.sin(t*c*3+d*9)**2;
        if(kind==='meteors'||kind==='rain'){
          const meteor=kind==='meteors',speed=meteor?230:350,dx=meteor?.89:.17;
          if(meteor&&a>.17)continue;
          y=(y+(t*(.7+c)*speed))%(h+180)-30;
          x=((a*(w+100)+w*2+dx*(h-y))%(w+120))-35;
          const tail=(meteor?54:14)*(c+.6);
          g.globalAlpha=alpha;g.beginPath();g.moveTo(x,y);
          if(meteor){
            const tr=g.createLinearGradient(x,y,x+dx*tail,y-tail);
            tr.addColorStop(0,scene.tint);tr.addColorStop(1,scene.tint+'00');g.strokeStyle=tr;
          }
          g.lineTo(x+dx*tail,y-tail);g.stroke();if(meteor)g.fillRect(x-1,y-1,2,2);
          continue;
        }
        if(kind==='snow'){y=(y+t*(20+c*36))%h;x+=Math.sin(t*.6+d*12)*16}
        if(kind==='network'||kind==='particles'){y=h-((y+t*(4+14*c))%h);x+=Math.cos(t*.4+d*20)*18}
        if(kind==='network'){
          for(const [u,v] of points){const dd=(u-x)**2+(v-y)**2;if(dd<16800){g.globalAlpha=(1-dd/16800)*.42;g.beginPath();g.moveTo(x,y);g.lineTo(u,v);g.stroke()}}
          points.push([x,y]);
        }
        g.globalAlpha=alpha;const r=.65+c*(kind==='snow'?2.25:1.33);
        g.beginPath();g.arc(x,y,r,0,tau);g.fill();
        if(kind==='stars'&&alpha>.91){g.fillRect(x-4,y-.45,8,.90);g.fillRect(x-.45,y-4,.90,8)}
      }
    }
    frame(0);
 }


 async function loadImage(jpeg){
   const img=new Image();img.src=jpeg;await img.decode();return img;
 }
 async function apply(scene,motion,sample){
   current={scene:{...scene},motion,sample};
   const ticket=++epoch,w=innerWidth,h=innerHeight;
   const kind=scene.wallpaper,photo=kind.startsWith('photo:');
   let image;
   if(photo){
      if(sample)image=sample;
      else if(photoKey===kind)image=photoImage;
      else{
        const data=await api('/api/live/photo?key='+encodeURIComponent(kind));
        image=await loadImage(data.jpeg);
        if(ticket!==epoch)return '';
        photoKey=kind;photoImage=image;
      }
   }
   layer.hidden=kind==='none'&&scene.effect==='none';
   layer.dataset.wallpaper=photo?'photo':kind;
   layer.dataset.effect=scene.effect;
   document.body.classList.toggle('hasScene',!layer.hidden);
   const key=kind+' '+w+' '+h;
   if(key!==still&&w>0&&h>0){
      art.hidden=kind==='none';
      art.dataset.ready='no';
      if(!art.hidden){
         paint(art,kind,w,h,image);
         art.dataset.viewport=w+'x'+h;
         art.dataset.ready='yes';
      }
      still=key;
   }
   art.style.filter='brightness('+(1-scene.dim/100)+')';
   const next=JSON.stringify([scene.effect,scene.intensity,scene.tint,motion,w,h]);
   if(next!==signature){move(scene,motion);signature=next}
   const wallpaper=photo?'Foto local':themes[kind]||kind;
   return (wallpaper.startsWith('blend:')?'Degradado':wallpaper)+' · '+effects[scene.effect]+(scene.effect!=='none'&&(!motion&&motion!==null||reduceFX.matches)?' · imagen fija':'');
 }
 function refresh(){
   if(!current)return;
   signature='';const {scene,motion,sample}=current;
   apply(scene,motion,sample).catch(e=>toast(e.message));
 }
 window.addEventListener('resize',()=>{clearTimeout(resizeWait);resizeWait=setTimeout(refresh,125)});
 document.addEventListener('visibilitychange',refresh);
 reduceFX.addEventListener?.('change',refresh);
 async function convert(file,max=2450000){
    if(!['image/jpeg','image/png','image/webp'].includes(file.type)||file.size>24*1024*1024)throw Error('Elige una foto JPG, PNG o WebP de hasta 24 MB.');
    const url=URL.createObjectURL(file);
    try{
       const img=await loadImage(url),c=el('canvas');
       const scale=Math.min(1,(max<1000000?1024:2048)/Math.max(img.naturalWidth,img.naturalHeight));
       c.width=Math.max(1,Math.round(img.naturalWidth*scale));c.height=Math.max(1,Math.round(img.naturalHeight*scale));
       const g=c.getContext('2d');g.fillStyle='#10101b';g.fillRect(0,0,c.width,c.height);
       g.drawImage(img,0,0,c.width,c.height);
       for(const quality of [.88,.72,.52]){
          const jpeg=c.toDataURL('image/jpeg',quality);
          if(jpeg.length<max)return jpeg;
       }
       throw Error('Elige una imagen más pequeña.');
    }finally{URL.revokeObjectURL(url)}
 }
 function choose(){
   const upload=el('input');upload.id='photoFile';upload.type='file';upload.accept='image/jpeg,image/png,image/webp';
   upload.onchange=async()=>{
      const file=upload.files?.[0];if(!file)return;
      try{
         upload.disabled=true;
         const saved=await api('/api/live/photo',{jpeg:await convert(file)});
         await DEM.ui.scene({wallpaper:saved.key});
         closeSheet();toast('Foto aplicada');
      }catch(e){toast(e.message)}finally{upload.disabled=false}
   };
   sheet('Elige la foto para el fondo',upload,el('p','Se guarda en este dispositivo.'));
 }
 return Object.freeze({apply,choose,convert,currentPhoto:()=>current?.scene?.wallpaper===photoKey?photoKey:null});
})();
