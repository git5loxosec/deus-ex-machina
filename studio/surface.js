// Input is inert SVG path data. Generate a bounded solid in object space.
function mountSurface(root, signal, profile) {
  const path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
  path.setAttribute('d', profile.path);
  const length = path.getTotalLength(), revolve = profile.sweep === 'revolve';
  if (!Number.isFinite(length) || length <= 0 || length > 1e6) throw Error('Perfil sin longitud válida');
  const vertices = [], faces = [], points = [];
  const sample = t => {
    const {x,y} = path.getPointAtLength(t * length);
    return [x,y];
  };
  // Subdivide bends while retaining sharp corners and limiting mobile costs.
  function segment(a,b,p,q,level) {
    const t=(a+b)/2, m=sample(t);
    const error=Math.hypot(m[0]-(p[0]+q[0])/2,m[1]-(p[1]+q[1])/2);
    if (level<3 || (level<7 && error>length/1100)) {
      segment(a,t,p,m,level+1);segment(t,b,m,q,level+1);
    } else points.push(p);
  }
  segment(0,1,sample(0),sample(1),0);
  if (revolve) points.push(sample(1));
  const xs=points.map(p=>p[0]), ys=points.map(p=>p[1]);
  const cx=(Math.max(...xs)+Math.min(...xs))/2, cy=(Math.max(...ys)+Math.min(...ys))/2;
  const span=Math.max(Math.max(...xs)-Math.min(...xs),Math.max(...ys)-Math.min(...ys));
  if (!(span>0)) throw Error('Perfil vacío');
  const n=points.length, segments=revolve?32:2;
  for (let k=0;k<segments;k++) {
    const theta=k*2*Math.PI/segments;
    for(const [x,y] of points) {
      vertices.push(revolve?[x*Math.cos(theta),y-cy,x*Math.sin(theta)]:
        [x-cx,y-cy,(k-.5)*span*profile.depth/100]);
    }
  }
  for(let k=0;k<(revolve?segments:1);k++){
    const a=k*n,b=(k+1)%segments*n;
    for(let i=0;i<(revolve?n-1:n);i++){
      const j=(i+1)%n;
      faces.push([a+i,a+j,b+j,b+i]);
    }
  }
  if(!revolve) faces.push(points.map((_,i)=>i),points.map((_,i)=>i+n).reverse());
  const radius=Math.max(...vertices.map(p=>Math.hypot(...p)));
  if(!Number.isFinite(radius)||radius<=0) throw Error('Volumen inválido');
  const c=document.createElement('canvas'), ctx=c.getContext('2d');
  c.width=c.height=320;
  c.dataset.faces=String(faces.length);
  c.dataset.vertices=String(vertices.length);
  root.append(c);
  const rgb=[1,3,5].map(i=>parseInt(profile.color.slice(i,i+2),16));
  const rotateY=([x,y,z],co,si)=>[x*co+z*si,y,z*co-x*si];
  const tilt=revolve ? .15 : -.27, ct=Math.cos(tilt), st=Math.sin(tilt);
  function paint(angle) {
    const co=Math.cos(angle),si=Math.sin(angle);
    const world=vertices.map(p=>{
      const [x,y,z]=rotateY(p,co,si);
      return [x,y*ct-z*st,y*st+z*ct];
    });
    const view=world.map(([x,y,z])=>{
      const scale=122/(radius-.16*z);
      return [160+scale*x,160+scale*y];
    });
    const layers=faces.map(f=>[f,f.reduce((s,i)=>s+world[i][2],0)/f.length]);
    layers.sort((a,b)=>a[1]-b[1]);
    ctx.clearRect(0,0,320,320);
    for(const [f] of layers){
      const [ax,ay,az]=world[f[0]], [bx,by,bz]=world[f[1]], [dx,dy,dz]=world[f[f.length-1]];
      const nx=(by-ay)*(dz-az)-(bz-az)*(dy-ay),ny=(bz-az)*(dx-ax)-(bx-ax)*(dz-az);
      const nz=(bx-ax)*(dy-ay)-(by-ay)*(dx-ax);
      const norm=Math.hypot(nx,ny,nz);
      if(norm<1e-10 && revolve)continue;
      const light=norm?Math.abs((-.39*nx-.61*ny+.68*nz)/norm):.82;
      const glow=48*Math.pow(light,8);
      ctx.fillStyle=ctx.strokeStyle='rgb('+rgb.map(v=>Math.min(255,v*(.37+.7*light)+glow)).join(',')+')';
      ctx.beginPath();ctx.moveTo(...view[f[0]]);
      for(let i=1;i<f.length;i++)ctx.lineTo(...view[f[i]]);
      ctx.closePath();ctx.fill();ctx.lineWidth=.8;ctx.stroke();
    }
  }
  paint(.38);
  const reduce=matchMedia('(prefers-reduced-motion: reduce)');
  let frame=0,last=0;
  function animate(now) {
    if(signal.aborted || reduce.matches || document.hidden)return;
    if(now-last>=50){last=now;paint(.38+now*.00045)}
    frame=requestAnimationFrame(animate);
  }
  function update(){
    cancelAnimationFrame(frame);
    if(profile.motion==='spin' && !reduce.matches && !document.hidden)frame=requestAnimationFrame(animate);
  }
  signal.addEventListener('abort',()=>cancelAnimationFrame(frame),{once:true});
  reduce.addEventListener('change',update,{signal});
  document.addEventListener('visibilitychange',update,{signal});
  update();
}
