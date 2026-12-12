'use strict';
// Cada autorretrato se reconstruye a partir de una semilla local y dos colores.
window.DemPortrait=(()=>{
  const palettes={cyan:['#16eaff','#9860ff'],violet:['#c27aff','#652bff'],jade:['#29ffc1','#00a4d7'],red:['#ff465d','#e570ff'],gold:['#ffd779','#fb6242']};
  const cache=new Map();
  const TAU=2*Math.PI;
  function draw({seed,tone}){
    const canvas=document.createElement('canvas');
    canvas.width=canvas.height=1080;
    const c=canvas.getContext('2d',{alpha:false});
    if(!c)throw Error('Lienzo no disponible');
    const [a,b]=palettes[tone]||palettes.cyan;
    let k=(seed>>>0)||1;
    function rand(){k^=k<<13;k^=k>>>17;k^=k<<5;return (k>>>0)/4294967296}
    const phase=rand()*TAU, tilt=(rand()-.5)*.42;
    c.fillStyle='#030512';c.fillRect(0,0,1080,1080);c.translate(540,540);
    function haze(x,y,r,col,opacity){
      const g=c.createRadialGradient(x,y,0,x,y,r);
      g.addColorStop(0,col);g.addColorStop(.44,col+'64');g.addColorStop(1,col+'00');
      c.globalAlpha=opacity;c.fillStyle=g;c.fillRect(x-r,y-r,r*2,r*2);
    }
    function star(x,y,r,color,alpha){
      c.globalAlpha=alpha;c.fillStyle=color;c.fillRect(x-r*.5,y-r*.5,r,r);
    }
    function ring(radius,color,alpha,width=1,start=0,end=TAU){
      c.beginPath();c.arc(0,0,radius,start,end);c.lineWidth=width;
      c.strokeStyle=color;c.globalAlpha=alpha;c.stroke();
    }
    c.globalCompositeOperation='lighter';
    haze(-260,-130,580,a,.13);haze(250,160,580,b,.2);
    for(let i=0;i<80;i++){
      const v=rand()*TAU,r=240+rand()*360;
      haze(Math.cos(v)*r,Math.sin(v)*r,25+rand()*160,Math.cos(v)<0?a:b,.016+rand()*.045);
    }
    for(let i=0;i<2500;i++){
      const x=rand()*1080-540,y=rand()*1080-540;
      star(x,y,.45+rand()**4*2.1,'#ddf6ff',rand()*.75);
      if(i%100===0){haze(x,y,15,a,.27);star(x,y,3.5,'#ffffff',.95)}
    }
    c.rotate(tilt);
    const grad=c.createLinearGradient(-350,-160,350,150);
    grad.addColorStop(0,a);grad.addColorStop(.52,'#bbd9ff');grad.addColorStop(1,b);
    // Corrientes de luz a ambos lados del núcleo.
    for(let side of [-1,1]){
      for(let j=0;j<58;j++){
        const f=j/58, bend=Math.sin(phase+f*4)*105;
        c.beginPath();c.moveTo(side*730,-350+f*565+bend);
        c.bezierCurveTo(side*390,300+f*360,side*360,-450+f*270,side*38,135-f*240);
        c.globalAlpha=.024+.09*f;c.lineWidth=.75+1.7*rand();c.strokeStyle=side<0?a:b;c.stroke();
      }
    }
    for(let r of [308,363,374,450])ring(r,grad,.28);
    for(let i=0;i<180;i++){
      const v=i*TAU/180,m=i%5===0;
      ring(m?387:380,grad,m?.65:.32,m?16:5,v,v+.003);
    }
    for(let i=0;i<13;i++){
      const t=rand()*TAU;ring(396+rand()*42,grad,.5,.8+rand()*1.8,t,t+rand()*.75);
      const x=Math.cos(t)*404,y=Math.sin(t)*404;
      haze(x,y,19,b,.42);star(x,y,4,'#dcefff',1);
    }
    c.globalCompositeOperation='source-over';
    c.fillStyle='#040715';c.globalAlpha=.89;c.beginPath();c.arc(0,0,259,0,TAU);c.fill();
    c.globalCompositeOperation='lighter';
    haze(-116,-60,305,a,.13);haze(116,80,290,b,.22);
    // Superficie toroidal. Las hebras cercanas se dibujan con mayor intensidad.
    const folds=3+(seed%3);
    for(let j=0;j<146;j++){
      c.beginPath();
      const f=j/146*TAU;
      for(let i=0;i<=440;i++){
        const t=i*TAU/440,p=f+folds*t+phase;
        const radius=218+57*Math.cos(p)+23*Math.sin(5*t+phase)+9*Math.sin(2*p+t);
        const x=Math.cos(t)*radius,y=Math.sin(t)*radius+Math.sin(p)*38;
        if(!i)c.moveTo(x,y);else c.lineTo(x,y);
      }
      c.lineWidth=.65+.62*rand();c.strokeStyle=grad;c.globalAlpha=.047+.065*(.5+.5*Math.cos(f));c.stroke();
    }
    for(let i=0;i<9000;i++){
      const t=rand()*TAU, r=239+Math.sin(folds*t+phase)*44+(rand()-.51)*rand()*228;
      const x=Math.cos(t)*r,y=Math.sin(t)*r;
      star(x,y,.45+rand()**3*2.55,x<0?a:b,.15+rand()*.8);
    }
    for(let i=0;i<6;i++){
      c.save();c.rotate(i*TAU/6+phase*.25);c.scale(1,.45+i*.037);
      ring(315+i*3,grad,.35,1.1);c.restore();
    }
    c.rotate(-tilt);
    haze(0,0,180,b,.43);haze(0,0,92,a,.36);
    ring(118,grad,.4,1);ring(121,grad,.25,1);
    // Emblema de DEM en el centro de la imagen.
    c.lineJoin='round';c.lineCap='round';
    for(const [width,alp] of [[26,.08],[13,.24],[6,.8],[2.8,1]]){
      c.strokeStyle=width<5?'#ffffff':a;c.globalAlpha=alp;c.lineWidth=width;
      c.beginPath();c.moveTo(-63,46);c.lineTo(0,-67);c.lineTo(63,46);
      c.moveTo(-80,62);c.lineTo(80,62);c.moveTo(-23,45);c.lineTo(0,3);c.lineTo(23,45);c.stroke();
    }
    for(const [x,y] of [[0,-67],[-80,62],[80,62]]){
      haze(x,y,35,a,.76);haze(x,y,13,'#ffffff',.9);
    }
    return canvas.toDataURL('image/png');
  }
  function mount(block,data){
    const figure=el('figure',undefined,'dem-portrait');
    const image=el('img');image.width=image.height=1080;
    image.alt='Autorretrato de DEM. Su emblema luminoso está rodeado por órbitas, estrellas e hilos de luz.';
    const caption=el('figcaption');
    const download=el('a','Guardar PNG');download.download='DEM-'+data.seed+'.png';
    const expand=btn('Ampliar',()=>sheet('Autorretrato de DEM',image.cloneNode()));
    caption.append(expand,download);figure.append(image,caption);block.append(figure);
    const render=()=>{
      if(!figure.isConnected)return;
      try{
        const key=data.seed+'/'+data.tone;
        let uri=cache.get(key);
        if(!uri){
          uri=draw(data);
          if(cache.size>=3)cache.delete(cache.keys().next().value);
          cache.set(key,uri);
        }
        image.src=uri;download.href=uri;
        image.onerror=()=>fail();
      }catch{fail()}
    };
    function fail(){
      figure.replaceChildren(el('p','No se pudo dibujar la imagen. Prueba a recargar este hilo.'));
      const status=block.querySelector('.identity span');
      if(status)status.textContent='Imagen pendiente';
    }
    if('IntersectionObserver' in window){
      const io=new IntersectionObserver(entries=>{
        if(!figure.isConnected || entries.some(entry=>entry.isIntersecting)){io.disconnect();render()}
      },{rootMargin:'150px'});
      io.observe(figure);
    }else requestAnimationFrame(render);
  }
  return {mount};
})();
