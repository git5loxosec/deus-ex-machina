#!/usr/bin/env python3
"""Pruebas locales para DEM v2. Requiere Python 3.9+.

Uso en Termux con DEM instalado
    python tests/aceptacion.py
Uso con otra copia del ejecutable
    python3 tests/aceptacion.py --dem ./bin/linux-x86_64/dem
Incluye --detalle para imprimir las diferencias. Se usa un directorio temporal por
caso, sin claves ni proveedor y sin iniciar el servidor. Solo se prueba el estado
declarativo devuelto por :ui. El ensayo visual de la guía requiere un navegador.
Código de salida 0 si todo coincide, 1 si hay diferencias y 2 si falla la ejecución.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

GALAXIA = "Pon un fondo de galaxia con estrellas fugaces"
AURORA = "Pon un fondo de aurora con partículas"
BOTON = "Cambia el botón de enviar a turquesa"
DORADO = "Ahora en dorado"
TITULO = "Cambia el título a «Mi universo»"
ESFERA = "Oculta tu esfera"
DOS = "Cambia el botón de enviar a azul y cambia el logo a dorado"
ROJO = "Cambia el botón de enviar a rojo"
AZ = "#438CFF"
ORO = "#FFC35C"
TUR = "#2DD4BF"
RED = "#F04454"

CAMPOS = ("fondo", "efecto", "titulo", "color_titulo", "esfera_oculta",
          "boton", "icono", "logo")
BASE = ("none", "none", None, None, False, None, None, None)

def meta(**cambios):
    return {**dict(zip(CAMPOS, BASE)), **cambios}

CASOS = [
    ([GALAXIA], meta(fondo="cosmos", efecto="meteors")),
    ([TITULO], meta(titulo="Mi universo")),
    ([DOS], meta(boton=AZ, logo=ORO)),
    ([AURORA+" y cambia el botón de enviar a turquesa"],
     meta(fondo="aurora", efecto="particles", boton=TUR)),
    ([BOTON, DORADO], meta(boton=ORO)),
    ([ESFERA, "Muestra tu esfera"], meta()),
    (["Pon un fondo degradado de azul a violeta"], meta(fondo="blend:#438CFF:#A879FF")),
    (["Pon un fondo de aurora", ROJO, ":ui deshacer"], meta(fondo="aurora")),
    (["Pon un fondo de galaxia sin estrellas fugaces"], meta(fondo="cosmos")),
    (["Cambia el título a «Lluvia de estrellas»"], meta(titulo="Lluvia de estrellas")),
    (["Cambia el título a «Azul»"], meta(titulo="Azul")),
    ([TITULO+" y oculta tu esfera"], meta(titulo="Mi universo", esfera_oculta=True)),
    (["Cambia el botón de enviar a azul y el logo a dorado"], meta(boton=AZ, logo=ORO)),
    (["Cambia el icono de enviar a azul", DORADO], meta(icono=ORO)),
    ([BOTON, "Ahora en dorado el logo"], meta(boton=TUR, logo=ORO)),
    ([BOTON, ":status", DORADO], meta(boton=ORO)),
    ([AURORA, "Ahora sin partículas"], meta(fondo="aurora")),
    ([AURORA, "Quita las partículas sin quitar el fondo"], meta(fondo="aurora")),
    (["Pon un fondo de aurora", ROJO, "Deshaz el cambio de fondo"], meta(boton=RED)),
    (["Pon un fondo de aurora con partículas\ny cambia el botón de enviar a turquesa"],
     meta(fondo="aurora", efecto="particles", boton=TUR)),
]

def extraer(look):
    rules=look.get("rules", {})
    def css(key, prop="color"):
        return rules.get(key,{}).get(prop)
    scene=look["scene"]
    return meta(fondo=scene["wallpaper"], efecto=scene["effect"],
                titulo=look.get("texts",{}).get("title"),
                color_titulo=css("title"), esfera_oculta="field" in look.get("hidden",[]),
                boton=css("send","background-color"), icono=css("send"), logo=css("brand"))

def probar(binario, ordenes, esperado):
    with tempfile.TemporaryDirectory(prefix="dem-revision-") as tmp:
        entorno={k:os.environ[k] for k in ("PATH","LANG","LC_ALL","TZ","PREFIX","LD_LIBRARY_PATH",
                 "LD_PRELOAD","TERMUX_VERSION","ANDROID_ROOT","ANDROID_DATA") if k in os.environ}
        entorno.update(HOME=tmp,XDG_CONFIG_HOME=tmp+"/config",DEM_WORKSPACE=tmp+"/work",TMPDIR=tmp)
        def ejecutar(orden):
            return subprocess.run([binario,"-q",orden],cwd=tmp,env=entorno,text=True,
                                  encoding="utf-8",capture_output=True,timeout=20)
        dif=[]
        for n,orden in enumerate(ordenes,1):
            p=ejecutar(orden)
            if p.returncode!=0 or "[done]" not in p.stdout:
                motivo=next((s for s in p.stdout.splitlines() if s.strip() and not s.startswith("[")), "")
                dif.append(f"paso {n} sin completar. {motivo[:105]}")
        p=ejecutar(":ui")
        if p.returncode:
            raise RuntimeError("No se pudo consultar el estado de DEM con :ui.")
        salida=p.stdout[p.stdout.index("{"):]
        observado=extraer(json.JSONDecoder().raw_decode(salida)[0]["apariencia"])
        for k,v in esperado.items():
            if observado[k]!=v:
                dif.append(f"{k} · esperado {v!r}, obtenido {observado[k]!r}")
        return dif

def main():
    parser=argparse.ArgumentParser(description="Comprueba 20 secuencias visuales locales en español.")
    parser.add_argument("--dem",default="dem",help="Ruta del ejecutable o nombre disponible en PATH")
    parser.add_argument("--detalle",action="store_true",help="Muestra las diferencias por campo")
    args=parser.parse_args()
    ruta=shutil.which(args.dem)
    if not ruta:
        parser.error("No se encontró DEM. Usa --dem con la ruta al ejecutable instalado.")
    binario=str(Path(ruta).resolve())
    correctos=0
    for n,(ordenes,esperado) in enumerate(CASOS,1):
        dif=probar(binario,ordenes,esperado)
        etiqueta="REVISAR" if dif else "OK"
        correctos+=int(not dif)
        print(f"{n:02}  {etiqueta:7}  "+"  /  ".join(s.replace("\n"," ↵ ") for s in ordenes))
        if args.detalle:
            for detalle in dif:
                print("    "+detalle)
    print(f"\n{correctos} de {len(CASOS)} coinciden. {len(CASOS)-correctos} por revisar.")
    print("Muestra dirigida de interpretación local. No mide la calidad de un modelo.")
    return int(correctos!=len(CASOS))

if __name__=="__main__":
    try:
        sys.exit(main())
    except (OSError, KeyError, ValueError, RuntimeError, subprocess.TimeoutExpired) as e:
        print("Prueba incompleta.", e, file=sys.stderr)
        sys.exit(2)
