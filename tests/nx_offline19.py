"""Deny all outgoing connections in this Linux process and children before imports."""
import os,sys,ctypes as c,runpy
os.environ.update(HF_HUB_OFFLINE='1',TRANSFORMERS_OFFLINE='1',HF_HUB_DISABLE_TELEMETRY='1',DO_NOT_TRACK='1',TOKENIZERS_PARALLELISM='false',OMP_NUM_THREADS='1',OPENBLAS_NUM_THREADS='1')
lib=c.CDLL('libseccomp.so.2')
lib.seccomp_init.restype=c.c_void_p
ctx=c.c_void_p(lib.seccomp_init(0x7fff0000))
if not ctx:raise RuntimeError('seccomp')
for call in [b'connect',b'sendto',b'sendmsg',b'sendmmsg']:
    n=lib.seccomp_syscall_resolve_name(call)
    if n<0 or lib.seccomp_rule_add(ctx,0x50001,n,0)!=0:raise RuntimeError('network deny')
if lib.seccomp_load(ctx)!=0:raise RuntimeError('cannot restrict network')
import socket
with socket.socket() as s:
    if s.connect_ex(('127.0.0.1',1))!=1:raise RuntimeError('guard')
sys.argv=sys.argv[1:]
runpy.run_path(sys.argv[0],run_name='__main__')
