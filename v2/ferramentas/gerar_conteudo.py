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

Correções do banco (`ferramentas/correcoes.json`): a semente é só leitura, então o que a auditoria
achou de errado (classificação, negrito perdido, tabela achatada, fórmula quebrada, duplicata,
questão sem condição de ser julgada) é corrigido aqui, na geração, com trocas exatas e conferidas:
se um texto antigo não for achado exatamente uma vez, o gerador para em vez de publicar errado.
Figuras que vieram como `IMG|nome.png` são procuradas em `ferramentas/extra/midia/`.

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
RE_IMG_SEM_ARQUIVO = re.compile(r"IMG\|([^\s|\]]+)")
RE_USO_PRIVADO = re.compile("[\ue000-\uf8ff]")  # glifo de fonte de símbolos que a extração do PDF deixou
RE_LETRA_MATEMATICA = re.compile("[\U0001d400-\U0001d7ff]")  # 𝑥 itálico matemático → x
CORRECOES_PADRAO = Path(__file__).resolve().parent / "correcoes.json"
EXTRA = Path(__file__).resolve().parent / "extra"


class Correcoes:
    """Aplica `correcoes.json` e confere que cada correção foi usada exatamente como escrita."""

    def __init__(self, caminho: Path):
        dados = json.loads(caminho.read_text(encoding="utf-8")) if caminho.exists() else {}
        self.assuntos: dict[str, dict[str, str | None]] = dados.get("assuntos", {})
        self.questoes: dict[str, dict] = dados.get("questoes", {})
        self.textos: dict[str, dict] = dados.get("textos", {})
        self.usadas: set[str] = set()
        self.erros: list[str] = []
        self.figuras = {f.name: f.relative_to(EXTRA).as_posix() for f in (EXTRA / "midia").rglob("*") if f.is_file()} \
            if (EXTRA / "midia").exists() else {}
        self.figuras_recuperadas: set[str] = set()

    def trocar(self, dono: str, campo: str, s: str | None, trocas: list) -> str | None:
        for i, (c, antigo, novo) in enumerate(trocas):
            if c != campo:
                continue
            n = (s or "").count(antigo)
            if n != 1:
                self.erros.append(f"{dono}.{campo}: texto antigo achado {n}× ({antigo[:50]!r})")
                continue
            s = s.replace(antigo, novo)
            self.usadas.add(f"{dono}#{i}")
        return s

    def limpar(self, s: str | None) -> str | None:
        """Limpeza que vale para todo o banco: hífen invisível, letra matemática, glifo privado, figura perdida."""
        if not s:
            return s
        s = s.replace("\u00ad", "")
        s = RE_LETRA_MATEMATICA.sub(lambda m: unicodedata.normalize("NFKC", m.group(0)), s)
        s = RE_USO_PRIVADO.sub("", s)

        def figura(m: re.Match) -> str:
            rel = self.figuras.get(m.group(1))
            if not rel:
                return m.group(0)  # continua IMG|: a tela avisa que a figura não veio
            self.figuras_recuperadas.add(rel)
            return f"\n\n[[img:{rel}]]\n\n"

        if "IMG|" in s:
            s = RE_IMG_SEM_ARQUIVO.sub(figura, s)
            s = re.sub(r"[ \t]*\n[ \t]*\n\s*", "\n\n", s).strip()
        return s

    def spec(self, spec: dict) -> dict:
        """Junta assuntos repetidos da spec (o peso e a contagem vão para o que fica)."""
        fusoes = self.assuntos.get(spec.get("id"), {})
        if not fusoes:
            return spec
        spec = json.loads(json.dumps(spec))
        todos = {x["id"]: x for d in spec.get("disciplinas", []) for x in d.get("assuntos", [])}
        for de, para in fusoes.items():
            if de not in todos:
                self.erros.append(f"{spec['id']}: assunto {de} não existe na spec")
            elif para is not None and para not in todos:
                self.erros.append(f"{spec['id']}: assunto {para} (destino de {de}) não existe na spec")
            elif para is not None:
                for k in ("historico", "questoes"):
                    if todos[de].get(k):
                        todos[para][k] = round((todos[para].get(k) or 0) + todos[de][k], 4)
        for d in spec.get("disciplinas", []):
            d["assuntos"] = [x for x in d.get("assuntos", []) if x["id"] not in fusoes]
        return spec

    def nao_usadas(self) -> list[str]:
        faltam = []
        for dono, grupo in ((q, self.questoes[q]) for q in self.questoes):
            for i, _ in enumerate(grupo.get("trocas", [])):
                if f"{dono}#{i}" not in self.usadas:
                    faltam.append(f"{dono} troca {i}")
        for dono, grupo in self.textos.items():
            for i, _ in enumerate(grupo.get("trocas", [])):
                if f"{dono}#{i}" not in self.usadas:
                    faltam.append(f"{dono} troca {i}")
        return faltam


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
    ap.add_argument("--correcoes", type=Path, default=CORRECOES_PADRAO)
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
    cor = Correcoes(a.correcoes)
    specs = {cid: cor.spec(s) for cid, s in specs.items()}
    banca_do_concurso = {cid: normalizar_banca(s.get("banca")) for cid, s in specs.items()}
    disc_do_assunto = {(cid, x["id"]): d["id"] for cid, s in specs.items()
                       for d in s.get("disciplinas", []) for x in d.get("assuntos", [])}
    ids_existentes: set[str] = set()
    orfas: dict[str, int] = {}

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
        ids_existentes.add(qid)
        tipo = r["tipo"] or "me"
        alt = json.loads(r["alternativas"]) if r["alternativas"] else None
        extra = json.loads(r["extra"]) if r["extra"] else {}
        corr = cor.questoes.get(qid, {})
        trocas = corr.get("trocas", [])
        enunciado = cor.limpar(cor.trocar(qid, "e", r["enunciado"], trocas))
        comentario = cor.limpar(cor.trocar(qid, "cm", r["comentario"], trocas))
        if alt:
            alt = {k: cor.limpar(cor.trocar(qid, f"alt.{k}", v, trocas)) for k, v in alt.items()}
        concurso, disciplina, assunto = r["concurso"], r["disciplina"], r["assunto"]
        fusao = cor.assuntos.get(concurso, {})
        if assunto in fusao:
            assunto = fusao[assunto]
            if assunto is None and not corr.get("a"):
                cor.erros.append(f"{qid}: o assunto {r['assunto']} sai da spec e a questão não foi reclassificada")
            elif assunto is not None:
                disciplina = disc_do_assunto[(concurso, assunto)]
        if corr.get("a"):
            assunto = corr["a"]
            if (concurso, assunto) not in disc_do_assunto:
                cor.erros.append(f"{qid}: assunto {assunto} não existe na spec de {concurso}")
            else:
                disciplina = disc_do_assunto[(concurso, assunto)]
        if corr.get("d") and corr["d"] != disciplina:
            cor.erros.append(f"{qid}: disciplina {corr['d']} não bate com o assunto {assunto}")
        if assunto and concurso in specs and (concurso, assunto) not in disc_do_assunto:
            orfas[concurso] = orfas.get(concurso, 0) + 1
        flags = corr.get("flags", 0)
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
            "id": qid, "c": concurso, "d": disciplina, "a": assunto, "n": r["taxon"] or None,
            "tp": tipo, "k": k, "g": r["correta"], "bn": bn, "o": origem, "ano": r["ano"],
            "b": round(float(b), 3), "w": palavras(enunciado, *(alt.values() if alt else [])), "s": fatia,
        }
        if flags:
            item["x"] = flags
        if r["texto_id"]:
            item["t"] = r["texto_id"]
            textos_usados.add(r["texto_id"])
        catalogo.append({k2: v for k2, v in item.items() if v is not None})
        texto = {"e": enunciado}
        if alt:
            texto["alt"] = alt
        if comentario:
            texto["cm"] = comentario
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
        for campo in (enunciado, comentario, *(alt.values() if alt else [])):
            for m in RE_IMG.findall(campo or ""):
                midias.add(m.strip())
        contagem["questoes"] += 1
        contagem["oficiais" if origem == "oficial" else ("ia" if origem == "ia" else "professor")] += 1

    # ---------- textos-base ----------
    textos: dict[str, dict] = {}
    for r in db.execute("SELECT id, titulo, conteudo, fonte FROM textos"):
        conteudo = cor.limpar(cor.trocar(r["id"], "conteudo", r["conteudo"], cor.textos.get(r["id"], {}).get("trocas", [])))
        textos[r["id"]] = {k: v for k, v in {"titulo": r["titulo"], "conteudo": conteudo, "fonte": r["fonte"]}.items() if v}
        for m in RE_IMG.findall(conteudo or ""):
            midias.add(m.strip())

    # ---------- as correções têm de ter sido todas usadas, exatamente como escritas ----------
    cor.erros += [f"{q}: questão citada em correcoes.json não existe" for q in cor.questoes if q not in ids_existentes]
    cor.erros += [f"{t}: texto citado em correcoes.json não existe" for t in cor.textos if t not in textos]
    cor.erros += [f"correção não aplicada: {x}" for x in cor.nao_usadas()]
    if cor.erros:
        print("Correções com problema (nada foi gravado):", *cor.erros, sep="\n  ", file=sys.stderr)
        return 1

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
        if not origem_img.exists():
            origem_img = EXTRA / rel  # figura recuperada fora da semente (ver Correcoes.limpar)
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
    print(json.dumps({"versao": versao, **indice["contagem"], "imagens_faltando": len(faltando),
                      "correcoes": len(cor.questoes), "figuras_recuperadas": len(cor.figuras_recuperadas),
                      "assunto_fora_da_spec": orfas}, ensure_ascii=False))
    if faltando:
        print("Imagens citadas sem arquivo:", ", ".join(faltando[:10]), "…" if len(faltando) > 10 else "")
    return 0


if __name__ == "__main__":
    sys.exit(main())
