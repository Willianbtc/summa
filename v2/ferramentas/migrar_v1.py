"""Leva o histórico de um perfil do Summa 1.x para o Summa 2.0.

Lê o banco da 1.x SOMENTE PARA LEITURA (nada é alterado nele) e grava um arquivo de backup do
Summa 2 (formato "summa2-backup"). No app: Ajustes → Backup → Importar arquivo.

    python -X utf8 ferramentas/migrar_v1.py <caminho do summa.db da 1.x> [--usuario N] [--saida arquivo.json]

O que vem:
- o concurso ativo do perfil (vira o alvo; a data da prova fica "ainda não sei", ajuste no app);
- cada resposta (questão, letra marcada, certeza, tempo, quando, com ajuda da IA ou não);
- as notas de redação;
- as questões que você importou na 1.x e que não estão no banco da 2.0 (com os mesmos ids).

O que fica de fora, de propósito (era assim também na 1.x):
- respostas devolvidas ("não li") e partidas descartadas: na 1.x já estavam fora de todas as contas;
- rating, liga e modos ranqueados: a 2.0 não tem isso (uma medida só).

Ids dos eventos são fixos ("v1-<usuário>-<resposta>"): rodar de novo e importar duas vezes não
duplica nada (a importação junta por id).
"""

from __future__ import annotations

import argparse
import json
import sqlite3
import sys
import time
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
CONTEUDO = RAIZ / "app" / "conteudo"
CERTEZA = {0: "chutei", 1: "acho", 2: "sei"}


def abrir_somente_leitura(caminho: Path) -> sqlite3.Connection:
    uri = caminho.resolve().as_uri() + "?mode=ro"
    c = sqlite3.connect(uri, uri=True)
    c.row_factory = sqlite3.Row
    return c


def colunas(c: sqlite3.Connection, tabela: str) -> set[str]:
    return {r["name"] for r in c.execute(f"PRAGMA table_info({tabela})")}


def tabelas(c: sqlite3.Connection) -> set[str]:
    return {r["name"] for r in c.execute("SELECT name FROM sqlite_master WHERE type='table'")}


def lista_de_alternativas(bruto: str | None) -> list[str]:
    if not bruto:
        return []
    try:
        v = json.loads(bruto)
    except json.JSONDecodeError:
        return []
    if isinstance(v, dict):
        return [str(v[k]) for k in sorted(v)]
    if isinstance(v, list):
        return [x if isinstance(x, str) else str(x.get("texto", "")) for x in v]
    return []


def migrar(db: Path, usuario: int | None) -> dict:
    c = abrir_somente_leitura(db)
    tem = tabelas(c)
    if "respostas" not in tem or "usuarios" not in tem:
        raise SystemExit("Este arquivo não parece um banco do Summa 1.x (faltam as tabelas usuarios/respostas).")

    usuarios = c.execute("SELECT id, nome, concurso_ativo, criado FROM usuarios ORDER BY id").fetchall()
    if not usuarios:
        raise SystemExit("Nenhum perfil neste banco.")
    if usuario is None:
        if len(usuarios) > 1:
            nomes = "\n".join(f"  --usuario {u['id']}   {u['nome']}" for u in usuarios)
            raise SystemExit(f"Este banco tem {len(usuarios)} perfis. Escolha um:\n{nomes}")
        usuario = usuarios[0]["id"]
    u = next((x for x in usuarios if x["id"] == usuario), None)
    if u is None:
        raise SystemExit(f"Perfil {usuario} não existe neste banco.")

    indice = json.loads((CONTEUDO / "indice.json").read_text(encoding="utf8"))
    catalogo = json.loads((CONTEUDO / "catalogo.json").read_text(encoding="utf8"))
    ids_v2 = {q["id"] for q in catalogo}
    specs = {s["id"]: s for s in indice["concursos"]}

    eventos: list[dict] = []
    t0 = u["criado"] or 0

    if u["concurso_ativo"] and u["concurso_ativo"] in specs:
        eventos.append({"id": f"v1-{usuario}-alvo", "t": t0, "tipo": "alvo", "concurso": u["concurso_ativo"], "dataProva": None})

    cr = colunas(c, "respostas")
    cs = colunas(c, "sessoes") if "sessoes" in tem else set()
    filtro_devolvida = "AND r.devolvida IS NULL" if "devolvida" in cr else ""
    filtro_descartada = (
        "AND NOT EXISTS (SELECT 1 FROM sessoes s WHERE s.id = r.sessao AND s.descartada IS NOT NULL)"
        if "descartada" in cs else ""
    )
    linhas = c.execute(
        f"""SELECT r.id, r.questao, r.resposta, r.certeza, r.ms, r.t, r.modo
            FROM respostas r
            WHERE r.usuario = ? {filtro_devolvida} {filtro_descartada}
            ORDER BY r.t, r.id""",
        (usuario,),
    ).fetchall()
    respondidas: set[str] = set()
    for r in linhas:
        marcada = (r["resposta"] or "").strip() or None
        ev = {
            "id": f"v1-{usuario}-{r['id']}", "t": int(r["t"]), "tipo": "resposta", "q": r["questao"],
            "marcada": marcada, "ms": int(r["ms"] or 0),
        }
        if marcada:
            # certeza não marcada na 1.x: "acho" (meio-termo honesto; nem prova de domínio nem chute)
            ev["certeza"] = CERTEZA.get(r["certeza"], "acho")
        if r["modo"] == "ajuda":
            ev["ajuda"] = True
        eventos.append(ev)
        respondidas.add(r["questao"])

    # redações (nota dada no fim de um simulado com redação)
    if "redacao_nota" in cs:
        filtro = "AND descartada IS NULL" if "descartada" in cs else ""
        for s in c.execute(
            f"SELECT id, COALESCE(fim, inicio) AS t, redacao_nota, concurso FROM sessoes WHERE usuario = ? AND redacao_nota IS NOT NULL {filtro}",
            (usuario,),
        ):
            mx = ((specs.get(s["concurso"]) or {}).get("redacao") or {}).get("pontos") or 100
            eventos.append({"id": f"v1-{usuario}-red-{s['id']}", "t": int(s["t"]), "tipo": "redacao",
                            "nota": float(s["redacao_nota"]), "max": float(mx), "tema": ""})

    # questões que só existem no banco da 1.x (pacotes importados pelo atleta): vão com o mesmo id
    pacote: list[dict] = []
    if "questoes" in tem:
        cq = colunas(c, "questoes")
        textos = {}
        if "textos" in tem:
            textos = {t["id"]: t for t in c.execute("SELECT id, titulo, conteudo FROM textos")}
        filtro_suspensa = "WHERE suspensa = 0" if "suspensa" in cq else ""
        for q in c.execute(f"SELECT * FROM questoes {filtro_suspensa}"):
            if q["id"] in ids_v2:
                continue
            item = {
                "id": q["id"], "concurso": q["concurso"] or "livre", "disciplina": q["disciplina"] or "geral",
                "assunto": q["assunto"] or "geral", "tipo": q["tipo"] or "me", "banca": q["banca"] or "",
                "enunciado": q["enunciado"], "alternativas": lista_de_alternativas(q["alternativas"]),
                "correta": q["correta"] or "", "comentario": q["comentario"] or "",
            }
            if q["taxon"]:
                item["taxon"] = q["taxon"]
            tb = textos.get(q["texto_id"]) if q["texto_id"] else None
            if tb:
                item["textoBase"] = {"titulo": tb["titulo"] or "", "conteudo": tb["conteudo"]}
            pacote.append(item)

    orfas = sorted(respondidas - ids_v2 - {p["id"] for p in pacote})
    c.close()
    return {
        "formato": "summa2-backup", "versao": 1, "gerado": int(time.time() * 1000),
        "perfil": {"nome": u["nome"]},
        "eventos": sorted(eventos, key=lambda e: (e["t"], e["id"])),
        "extra": {"questoes": [], "concursos": [], "pacote": pacote},
        "_migracao": {"origem": "Summa 1.x", "respostas": len(linhas), "questoes_proprias": len(pacote), "sem_questao": len(orfas)},
    }


def main() -> int:
    ap = argparse.ArgumentParser(description="Converte um perfil do Summa 1.x em backup do Summa 2.0.")
    ap.add_argument("banco", type=Path, help="summa.db da 1.x (é só lido)")
    ap.add_argument("--usuario", type=int, help="id do perfil, se o banco tiver mais de um")
    ap.add_argument("--saida", type=Path, help="arquivo de saída (padrão: summa2-migrado-<nome>.json ao lado do banco)")
    a = ap.parse_args()
    if not a.banco.is_file():
        print(f"Não achei {a.banco}", file=sys.stderr)
        return 1
    b = migrar(a.banco, a.usuario)
    nome = "".join(ch if ch.isalnum() else "-" for ch in b["perfil"]["nome"]).strip("-").lower() or "perfil"
    saida = a.saida or a.banco.with_name(f"summa2-migrado-{nome}.json")
    saida.write_text(json.dumps(b, ensure_ascii=False), encoding="utf8")
    m = b["_migracao"]
    print(f"{saida}: {m['respostas']} respostas, {m['questoes_proprias']} questões suas, "
          f"{len(b['eventos'])} eventos" + (f"; {m['sem_questao']} respostas de questões que não existem mais ficam sem efeito" if m["sem_questao"] else "") + ".")
    print("No Summa 2.0: Ajustes → Backup → Importar arquivo.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
