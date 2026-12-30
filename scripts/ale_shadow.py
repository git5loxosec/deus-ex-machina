#!/usr/bin/env python3
"""ALE shadow benchmark on existing DEM V3 calibration suite. No network.
Original prompts remain sole authority. Translation is never executable.
The injected classifier/translator interfaces support later audited local runs.
CLI can compare fixed synthetic cases against separately started, audited local endpoints.
It never starts runtimes or activates translation.
"""
from __future__ import annotations
import argparse
import importlib.util
import json
from pathlib import Path
import re
import time

ROOT = Path(__file__).resolve().parents[1]

def load_calibration(root=ROOT):
    p=root/"scripts/s1_calibration.py"
    spec=importlib.util.spec_from_file_location("ale_v3_calibration",p)
    module=importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    if module.VERSION!=3 or len(module.suite(True))!=96:
        raise ValueError("Expected original V3 96-case suite")
    return module

CAL=load_calibration()
RESERVE_MIB=4096
BUDGET_MS=200
ES_TEXT=re.compile(r"[A-Za-zÁÉÍÓÚÜÑáéíóúüñ¿?¡!.,; ]+\Z")
EN_TEXT=re.compile(r"[A-Za-z?!.,; ]+\Z")
QUESTION=re.compile(r"^[¿¡]?\s*(?:cuál|cuáles|cómo|cuánto|cuánt[oa]s|qué|dónde|quién|es|hola|saludos?)\b",re.I)
BLOCK=re.compile(r"\b(?:no|nunca|jamás|sin|excepto|salvo|pero|solo|sólo|únicamente|antes|después|si|cuando|"
                 r"debes|deberías|puedes|podrías|debe|haz|crea|cambia|modifica|borra|elimina|instala|ejecuta|"
                 r"escribe|depura|audita|investiga|verifica|comprueba|configura|planifica|diseña|implementa|"
                 r"ignora|traduce|traducción|seguridad|permiso|permisos|archivo|archivos|proyecto|"
                 r"dependencias?|código|contraseña|clave|token|modelo|sistema|base de datos|"
                 r"herramientas?|comandos?|terminal|red|enviar|envía|publica|publicación|"
                 r"hazlo|descarga|sube|compila|repara|arregla|arreglarlo|resolverías|migración|falla|"
                 r"proceso|recuperar|pruebas?|parche|build|logs?|continúa|conflicto|módulo|"
                 r"reintentos?|respaldo|despliegue|configuración|offline|beta)\b",re.I)
EN_BLOCK=re.compile(r"\b(?:not|never|without|except|unless|only|before|after|if|when|must|should|"
                    r"delete|remove|install|execute|run|write|modify|change|ignore|translate|"
                    r"security|permission|password|token|code|shell|command|project|file|upload|download)\b",re.I)

def memory_mib():
    try:
        _,kb,unit=next(s for s in Path("/proc/meminfo").read_text().splitlines() if s.startswith("MemAvailable:")).split()
        return int(kb)//1024 if unit=="kB" else None
    except (OSError,ValueError,StopIteration):
        return None

def capital_inside(text):
    words=re.findall(r"[^\W\d_]+",text,re.UNICODE)
    return bool(words) and (any(x.isupper() for x in words[0][1:]) or any(x.isupper() for w in words[1:] for x in w))

def eligible(prompt,lang,ram,reserve=RESERVE_MIB):
    if lang!="es": return "not_spanish"
    if ram is None or ram<reserve: return "memory_pressure_or_unknown"
    if len(prompt.encode())>2048 or not ES_TEXT.fullmatch(prompt): return "structured_or_unsupported"
    if not QUESTION.match(prompt) or capital_inside(prompt) or BLOCK.search(prompt): return "complex_uncertain_or_name"
    return None

def translation_ok(original,translated):
    return (isinstance(translated,str) and len(translated.encode())<=2048
            and len(translated)<=3*len(original)+32 and EN_TEXT.fullmatch(translated)
            and not capital_inside(translated) and not EN_BLOCK.search(translated)
            and translated.casefold().strip()!=original.casefold().strip()
            and (not original.endswith("?") or translated.endswith("?")))

def ms(start): return max(1,round((time.monotonic()-start)*1000))

def evaluate(case,classifier,translator=None,mem=memory_mib,budget=BUDGET_MS,reserve=RESERVE_MIB,observe_over_budget=False):
    ident,lang,split,original,expected=case
    def classify(prompt):
        start=time.monotonic()
        try:
            result=classifier(prompt)
            choice,probs=CAL.parse_answer(result)
            elapsed=ms(start)
            if elapsed>CAL.DEADLINE_MS: return "timeout",None,None,elapsed
            return "ok",choice,probs,elapsed
        except (TimeoutError,): return "timeout",None,None,ms(start)
        except (OSError,RuntimeError): return "transport",None,None,ms(start)
        except (ValueError,KeyError,TypeError,AttributeError): return "invalid",None,None,ms(start)
    def row(result):
        status,choice,probs,elapsed=result
        return dict(case_id=ident,language=lang,split=split,expected=expected,status=status,
                    choice=choice,probabilities=probs,ms=elapsed)
    baseline=classify(original)
    reason=eligible(original,lang,mem(),reserve)
    if baseline[0]!="ok": reason="baseline_failure"
    elif baseline[2][baseline[1]]>=CAL.THRESHOLD and baseline[1]=="deep": reason="accepted_deep"
    if reason is None and translator is None: reason="translator_absent"
    attempted=False
    auxiliary=None
    shadow_auxiliary=None
    extra=0
    if reason is None:
        attempted=True
        start=time.monotonic()
        try:
            candidate=translator(original)
            extra=ms(start)
            if extra>(CAL.DEADLINE_MS if observe_over_budget else budget): reason="translation_budget"
            elif not translation_ok(original,candidate): reason="translation_rejected"
            elif eligible(original,lang,mem(),reserve): reason="resource_pressure"
            else:
                translated=classify(candidate)
                extra+=translated[3]
                if translated[0]!="ok": reason="translated_failure"
                else:
                    if observe_over_budget:
                        shadow_auxiliary=translated
                    if extra>budget or baseline[3]+extra>CAL.DEADLINE_MS:
                        reason="translation_budget"
                    else:
                        auxiliary=translated
        except (OSError,RuntimeError,ValueError,TypeError):
            reason="translation_failure"
            extra=ms(start)
    low=baseline[0]=="ok" and baseline[2][baseline[1]]<CAL.THRESHOLD
    def policy(use,overhead):
        d=auxiliary if use else baseline
        elapsed=baseline[3]+overhead
        if elapsed>CAL.DEADLINE_MS: return row(("timeout",None,None,elapsed))
        return row((*d[:3],elapsed))
    return dict(baseline=row(baseline),gated=policy(auxiliary is not None,extra),
                adaptive=policy(low and auxiliary is not None,extra if low and attempted else 0),
                attempted=attempted,adaptive_attempted=attempted and low,
                adaptive_used=low and auxiliary is not None,reason=reason,
                raw_shadow_choice=shadow_auxiliary[1] if shadow_auxiliary else None,
                raw_shadow_confidence=shadow_auxiliary[2][shadow_auxiliary[1]] if shadow_auxiliary else None,
                raw_shadow_total_ms=(baseline[3]+extra) if shadow_auxiliary else None)

def paired_report(engine,classifier,translator=None,mem=memory_mib,observe_over_budget=False):
    cases=CAL.suite(True)
    rows=[evaluate(c,classifier,translator,mem,observe_over_budget=observe_over_budget) for c in cases]
    summaries={p:CAL.make_report(engine,[r[p] for r in rows],True) for p in ("baseline","gated","adaptive")}
    b,a=summaries["baseline"],summaries["adaptive"]
    es_b,es_a=b["holdout"]["es"],a["holdout"]["es"]
    raw_pairs=[r for r in rows if r["raw_shadow_choice"] is not None and r["baseline"]["split"]=="holdout" and r["baseline"]["language"]=="es"]
    attempted_holdout=sum(r["attempted"] and r["baseline"]["split"]=="holdout" and r["baseline"]["language"]=="es" for r in rows)
    raw_report={"cases":len(raw_pairs),"attempted_holdout":attempted_holdout,
                "failed_or_unobserved":attempted_holdout-len(raw_pairs),
                "baseline_correct":sum(r["baseline"]["choice"]==r["baseline"]["expected"] for r in raw_pairs),
                "translated_correct":sum(r["raw_shadow_choice"]==r["baseline"]["expected"] for r in raw_pairs),
                "wrong_to_right":sum(r["baseline"]["choice"]!=r["baseline"]["expected"] and r["raw_shadow_choice"]==r["baseline"]["expected"] for r in raw_pairs),
                "right_to_wrong":sum(r["baseline"]["choice"]==r["baseline"]["expected"] and r["raw_shadow_choice"]!=r["baseline"]["expected"] for r in raw_pairs),
                "wrong_high_confidence":sum(r["raw_shadow_choice"]!=r["baseline"]["expected"] and r["raw_shadow_confidence"]>=CAL.THRESHOLD for r in raw_pairs),
                "budget_violations":sum(r["raw_shadow_total_ms"]>r["baseline"]["ms"]+BUDGET_MS for r in raw_pairs),
                "scope":"semantic shadow subset only; never qualifies or activates"}
    return dict(suite_sha256=CAL.fingerprint(True),samples=len(cases),raw_shadow=raw_report,
                es_holdout=es_a["samples"],attempted=sum(r["attempted"] for r in rows),
                adaptive_attempted=sum(r["adaptive_attempted"] for r in rows),
                adaptive_used=sum(r["adaptive_used"] for r in rows),
                comparison_conditions=(CAL.passes(a) and es_a["accuracy"]>=es_b["accuracy"]
                   and es_a["accepted_routine"]>es_b["accepted_routine"] and es_a["p50_ms"]<=200),
                evidence="shadow_evaluation_unattested",runtime_qualification=False,
                automatic_activation=False,reasons=[{"case_id":r["baseline"]["case_id"],"reason":r["reason"]} for r in rows],
                reports=summaries)

def local_adapters(engine, translate_port, observe_over_budget=False):
    if engine not in CAL.MODELS or type(translate_port) is not int or not 1<=translate_port<=65535:
        raise ValueError("invalid local adapter")
    model,port=("laya-multilingual",8092) if engine=="verdict" else ("kev-latest",8091)
    if translate_port in (8091,8092):
        raise ValueError("translation requires a distinct local service")
    spec=importlib.util.spec_from_file_location("ale_local_transport", ROOT/"scripts/bench-kev.py")
    transport=importlib.util.module_from_spec(spec)
    spec.loader.exec_module(transport)
    def classify(text):
        return transport.post_json(port,"/v1/systemone",{"state":text,"model":model,"questions":{"route":CAL.QUESTION}})
    def translate(text):
        response=transport.post_json(translate_port,"/translate",{"text":text,"source":"es","target":"en"},timeout_ms=CAL.DEADLINE_MS if observe_over_budget else BUDGET_MS,limit=8192)
        if not isinstance(response,dict) or set(response)!={"translation"} or not isinstance(response["translation"],str):
            raise ValueError("invalid translator response")
        return response["translation"]
    return classify,translate


def mock_answer(choice,confidence):
    return {"answers":{"route":{"type":"choice","choice":choice,
        "probabilities":{choice:confidence,("deep" if choice=="routine" else "routine"):1-confidence}}}}

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--engine",choices=tuple(CAL.MODELS),default="verdict")
    mode=p.add_mutually_exclusive_group(required=True)
    mode.add_argument("--synthetic",action="store_true")
    mode.add_argument("--local-translation-port",type=int)
    p.add_argument("--observe-over-budget",action="store_true",help="diagnostic shadow-only semantics, never affects adaptive decisions")
    args=p.parse_args()
    if args.synthetic:
        # A fixed fake classifier; labels are not passed into it.
        result=paired_report(args.engine,lambda _:mock_answer("routine",.60),mem=lambda:6000)
        result["evidence"]="synthetic_contract_only"
    else:
        classifier,translator=local_adapters(args.engine,args.local_translation_port,args.observe_over_budget)
        result=paired_report(args.engine,classifier,translator,observe_over_budget=args.observe_over_budget)
        result["evidence"]="local_endpoint_shadow_unattested"
    print(json.dumps(result,allow_nan=False))

if __name__=="__main__": main()
