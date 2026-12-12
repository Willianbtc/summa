#!/usr/bin/env python3
"""Gera o conteúdo estático do Summa 2.0 a partir da semente da 1.x (só leitura).

O Summa 2.0 não copia questões para o banco de cada usuário: o conteúdo é um arquivo estático,
versionado por hash, servido junto com o app. Correção de texto chega a todos na próxima abertura;
o usuário só guarda eventos (respostas) que apontam para ids que nunca mudam.

Saída (pasta `app/conteudo/`):
  indice.json     concursos (specs), taxonomia, provas, lista de arquivos com hash
  catalogo.json   o que o motor precisa de cada questão (sem texto): concurso, assunto, nó,
                  tipo, gabarito, banca normalizada, origem, dificuldade a priori, palavras
  q/NN.json       o texto das questões, em 32 fatias (carregadas sob demanda)
  textos.json     textos-base compartilhados
  midia/...       só as imagens citadas

Uso:  python -X utf8 v2/ferramentas/gerar_conteudo.py [--semente PASTA] [--saida PASTA]
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import shutil
import sqlite3
import sys
import unicodedata
from datetime import date
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[2]  # .../Summa
SEMENTE_PADRAO = RAIZ / "app" / "src-tauri" / "semente"
SAIDA_PADRAO = RAIZ / "v2" / "app" / "conteudo"
FATIAS = 32
FLAG_ANULADA, FLAG_DESATUALIZADA, FLAG_DUPLICADA, FLAG_SUSPENSA = 1, 2, 4, 8
ROTULO_B = {"facil": -1.0, "media": 0.0, "dificil": 1.0}
RE_IMG = re.compile(r"\[\[img:([^\]|]+)")


def fnv1a(s: str) -> int:
    h = 0x811C9DC5
    for b in s.encode("utf-8"):
        h ^= b
        h = (h * 0x01000193) & 0xFFFFFFFF
    return h


def normalizar_banca(nome: str | None) -> str | None:
    """'Fundação CESGRANRIO', 'Cesgranrio (estilo)' → 'cesgranrio'; 'Cespe/UnB' → 'cebraspe'."""
    if not nome:
        return None
    s = unicodedata.normalize("NFKD", nome).encode("ascii", "ignore").decode().lower()
    s = re.sub(r"\(.*?\)", " ", s).replace("fundacao", " ").strip()
    if "cesgranrio" in s:
        return "cesgranrio"
    if "cespe" in s or "cebraspe" in s:
        return "cebraspe"
    if "fcc" in s or "carlos chagas" in s:
        return "fcc"
    if "fgv" in s or "getulio" in s:
        return "fgv"
    if "vunesp" in s:
        return "vunesp"
    if "aocp" in s:
        return "aocp"
    s = re.sub(r"[^a-z0-9]+", "-", s).strip("-")
    return s or None


def palavras(*textos: str | None) -> int:
    return sum(len(re.findall(r"\w+", t or "")) for t in textos)


def gravar_json(caminho: Path, obj) -> str:
    dados = json.dumps(obj, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    caminho.parent.mkdir(parents=True, exist_ok=True)
    caminho.write_bytes(dados)
    return hashlib.sha256(dados).hexdigest()[:12]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--semente", type=Path, default=SEMENTE_PADRAO)
    ap.add_argument("--saida", type=Path, default=SAIDA_PADRAO)
    a = ap.parse_args()
    db_path = a.semente / "summa.db"
    if not db_path.exists():
        print(f"Semente sem summa.db: {db_path}", file=sys.stderr)
        return 1
    db = sqlite3.connect(f"file:{db_path.as_posix()}?mode=ro", uri=True)
    db.row_factory = sqlite3.Row

    # ---------- concursos (a spec é o edital como dado) ----------
    specs: dict[str, dict] = {}
    for r in db.execute("SELECT id, spec FROM concursos"):
        specs[r["id"]] = json.loads(r["spec"])
    pasta_specs = a.semente / "concursos"
    if pasta_specs.exists():  # os arquivos conferidos nos editais mandam (D-033 da 1.x)
        for f in sorted(pasta_specs.glob("*.json")):
            s = json.loads(f.read_text(encoding="utf-8"))
            if s.get("id"):
                specs[s["id"]] = s
    banca_do_concurso = {cid: normalizar_banca(s.get("banca")) for cid, s in specs.items()}

    # ---------- taxonomia ----------
    taxon = [[r["id"], r["pai"], r["nome"], r["nivel"]] for r in db.execute("SELECT id, pai, nome, nivel FROM taxon ORDER BY id")]

    # ---------- dificuldade pela IA (régua ancoras-1: b = (nível − 3) × 0,6) ----------
    nivel_ia: dict[str, float] = {}
    for r in db.execute("SELECT questao, AVG(nivel) AS n FROM dificuldades GROUP BY questao"):
        nivel_ia[r["questao"]] = r["n"]

    # ---------- questões ----------
    catalogo: list[dict] = []
    fatias: list[dict] = [dict() for _ in range(FATIAS)]
    midias: set[str] = set()
    textos_usados: set[str] = set()
    contagem = {"questoes": 0, "oficiais": 0, "professor": 0, "ia": 0}
    for r in db.execute("SELECT * FROM questoes ORDER BY id"):
        qid = r["id"]
        tipo = r["tipo"] or "me"
        alt = json.loads(r["alternativas"]) if r["alternativas"] else None
        extra = json.loads(r["extra"]) if r["extra"] else {}
        flags = 0
        if r["anulada"]:
            flags |= FLAG_ANULADA
        if r["desatualizada"]:
            flags |= FLAG_DESATUALIZADA
        if r["dup_de"]:
            flags |= FLAG_DUPLICADA
        if r["suspensa"]:
            flags |= FLAG_SUSPENSA
        origem = r["origem"] or "professor"
        # banca da questão para o pool (D-043 da 1.x): a dela se oficial; senão a do concurso para o qual foi escrita
        bn = normalizar_banca(r["banca"]) if origem == "oficial" and r["banca"] else banca_do_concurso.get(r["concurso"])
        if qid in nivel_ia:
            b = (nivel_ia[qid] - 3.0) * 0.6
        elif r["b0"] is not None:
            b = r["b0"]
        else:
            b = ROTULO_B.get(r["dificuldade"] or "media", 0.0)
        fatia = fnv1a(qid) % FATIAS
        k = len(alt) if (tipo == "me" and alt) else (2 if tipo == "ce" else 0)
        item = {
            "id": qid, "c": r["concurso"], "d": r["disciplina"], "a": r["assunto"], "n": r["taxon"] or None,
            "tp": tipo, "k": k, "g": r["correta"], "bn": bn, "o": origem, "ano": r["ano"],
            "b": round(float(b), 3), "w": palavras(r["enunciado"], *(alt.values() if alt else [])), "s": fatia,
        }
        if flags:
            item["x"] = flags
        if r["texto_id"]:
            item["t"] = r["texto_id"]
            textos_usados.add(r["texto_id"])
        catalogo.append({k2: v for k2, v in item.items() if v is not None})
        texto = {"e": r["enunciado"]}
        if alt:
            texto["alt"] = alt
        if r["comentario"]:
            texto["cm"] = r["comentario"]
        if r["base"]:
            texto["base"] = r["base"]
        if r["prova"]:
            texto["prova"] = r["prova"]
        if r["orgao"]:
            texto["orgao"] = r["orgao"]
        if r["cargo"]:
            texto["cargo"] = r["cargo"]
        if r["autor"]:
            texto["autor"] = r["autor"]
        if r["banca"]:
            texto["banca"] = r["banca"]
        if extra.get("distratores"):
            texto["dist"] = extra["distratores"]
        for chave in ("rubrica", "espelho", "max", "linhas"):
            if extra.get(chave) is not None:
                texto[chave] = extra[chave]
        fatias[fatia][qid] = texto
        for campo in (r["enunciado"], r["comentario"], *(alt.values() if alt else [])):
            for m in RE_IMG.findall(campo or ""):
                midias.add(m.strip())
        contagem["questoes"] += 1
        contagem["oficiais" if origem == "oficial" else ("ia" if origem == "ia" else "professor")] += 1

    # ---------- textos-base ----------
    textos: dict[str, dict] = {}
    for r in db.execute("SELECT id, titulo, conteudo, fonte FROM textos"):
        textos[r["id"]] = {k: v for k, v in {"titulo": r["titulo"], "conteudo": r["conteudo"], "fonte": r["fonte"]}.items() if v}
        for m in RE_IMG.findall(r["conteudo"] or ""):
            midias.add(m.strip())

    # ---------- provas (simulados fixos e provas anteriores) ----------
    provas = []
    for p in db.execute("SELECT * FROM provas ORDER BY concurso, ordem, id"):
        itens = [x["questao"] for x in db.execute("SELECT questao FROM prova_itens WHERE prova = ? ORDER BY numero", (p["id"],))]
        if not itens:
            continue
        provas.append({k: v for k, v in {
            "id": p["id"], "concurso": p["concurso"], "titulo": p["titulo"], "descricao": p["descricao"],
            "duracao_min": p["duracao_min"], "itens": itens,
        }.items() if v is not None})

    # ---------- gravar ----------
    saida: Path = a.saida
    if saida.exists():
        shutil.rmtree(saida)
    (saida / "q").mkdir(parents=True)
    arquivos = []
    for i, f in enumerate(fatias):
        h = gravar_json(saida / "q" / f"{i:02d}.json", f)
        arquivos.append({"arquivo": f"q/{i:02d}.json", "hash": h, "n": len(f)})
    h_cat = gravar_json(saida / "catalogo.json", catalogo)
    h_txt = gravar_json(saida / "textos.json", textos)
    faltando = []
    copiadas = []
    for m in sorted(midias):
        rel = m.replace("\\", "/").lstrip("/")
        origem_img = a.semente / rel
        if not origem_img.exists() or ".." in rel:
            faltando.append(rel)
            continue
        destino = saida / rel
        destino.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(origem_img, destino)
        copiadas.append(rel)
    versao = hashlib.sha256((h_cat + h_txt + "".join(x["hash"] for x in arquivos)).encode()).hexdigest()[:10]
    indice = {
        "formato": "summa2-conteudo", "versao": versao, "gerado": date.today().isoformat(),
        "origem": "semente da 1.x (" + json.loads((a.semente / "semente.json").read_text(encoding="utf-8")).get("programa", "?") + ")"
        if (a.semente / "semente.json").exists() else "semente da 1.x",
        "contagem": {**contagem, "provas": len(provas), "textos": len(textos), "imagens": len(copiadas), "nos": len(taxon)},
        "catalogo": {"arquivo": "catalogo.json", "hash": h_cat},
        "textos": {"arquivo": "textos.json", "hash": h_txt},
        "fatias": arquivos,
        "midia": copiadas,
        "concursos": sorted(specs.values(), key=lambda s: (s.get("ordem", 99), s.get("id", ""))),
        "taxon": taxon,
        "provas": provas,
    }
    gravar_json(saida / "indice.json", indice)
    print(json.dumps({"versao": versao, **indice["contagem"], "imagens_faltando": len(faltando)}, ensure_ascii=False))
    if faltando:
        print("Imagens citadas sem arquivo:", ", ".join(faltando[:10]), "…" if len(faltando) > 10 else "")
    return 0


if __name__ == "__main__":
    sys.exit(main())
