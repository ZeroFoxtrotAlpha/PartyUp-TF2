"""Turns picture.hlsl into picture.vs and picture.ps, with the compiler that comes with Windows. Run it after changing the shader."""
import ctypes
from pathlib import Path

HERE = Path(__file__).resolve().parent
d3d = ctypes.WinDLL('d3dcompiler_47')


def blob(p):
    table = ctypes.cast(ctypes.cast(p, ctypes.POINTER(ctypes.c_void_p))[0], ctypes.POINTER(ctypes.c_void_p))
    start = ctypes.WINFUNCTYPE(ctypes.c_void_p, ctypes.c_void_p)(table[3])(p)
    size = ctypes.WINFUNCTYPE(ctypes.c_size_t, ctypes.c_void_p)(table[4])(p)
    return ctypes.string_at(start, size)


def build(entry, target, to):
    text = (HERE / 'picture.hlsl').read_bytes()
    code, errors = ctypes.c_void_p(), ctypes.c_void_p()
    r = d3d.D3DCompile(text, ctypes.c_size_t(len(text)), None, None, None, entry, target, 1 << 15, 0, ctypes.byref(code), ctypes.byref(errors))
    if r:
        raise SystemExit(blob(errors).decode() if errors else hex(r & 0xffffffff))
    data, stripped = blob(code), ctypes.c_void_p()
    # Without the names and notes nobody needs.
    if not d3d.D3DStripShader(data, ctypes.c_size_t(len(data)), 1 | 2 | 4, ctypes.byref(stripped)):
        data = blob(stripped)
    (HERE / to).write_bytes(data)
    print(to, len(data), 'bytes')


build(b'corner', b'vs_4_0', 'picture.vs')
build(b'colour', b'ps_4_0', 'picture.ps')
