"""Copia os desenhistas para dentro do modelo de aula: app/ui/js/lib/mat.js (fórmulas, entre
MAT:INICIO e MAT:FIM) e app/ui/js/lib/mol.js (moléculas, entre MOL:INICIO e MOL:FIM).

A aula é um arquivo só, sem internet: os desenhistas vão embutidos nela.
Rode depois de mexer em mat.js ou mol.js:  python -X utf8 ferramentas/sincronizar-mat.py
(os testes `modelo_de_aula_tem_o_mat_atual` e `modelo_de_aula_tem_o_mol_atual` em
crates/nucleo/src/pasta.rs avisam se esquecer).
"""
import pathlib, re

raiz = pathlib.Path(__file__).resolve().parent.parent
modelo_p = raiz / "modelos/pasta-do-atleta/.claude/skills/summa-aula/modelo.html"
modelo = modelo_p.read_text(encoding="utf-8")


def corpo(arquivo):
    return re.sub(r"^export ", "", (raiz / "app/ui/js/lib" / arquivo).read_text(encoding="utf-8"), flags=re.M).strip()


def colar(modelo, nome, arquivo, conteudo, depois_de=None):
    ini = f"/* {nome}:INICIO (copiado de app/ui/js/lib/{arquivo} pelo próprio Summa; não edite aqui) */"
    fim = f"/* {nome}:FIM */"
    if ini not in modelo:  # primeira vez: o bloco entra logo depois do outro desenhista
        modelo = modelo.replace(depois_de, depois_de + "\n" + ini + "\n" + fim, 1)
    a, b = modelo.index(ini) + len(ini), modelo.index(fim)
    return modelo[:a] + "\n" + conteudo + "\n" + modelo[b:]


mat = corpo("mat.js")
modelo = colar(modelo, "MAT", "mat.js", mat)
# o mol.js vai num escopo próprio (nomes como soma, media, linha não esbarram nos do mat.js)
mol = corpo("mol.js")
modelo = colar(modelo, "MOL", "mol.js", "const Mol = (() => {\n" + mol + "\nreturn { figuraMolecula, svgMolecula, formulaMolecular, formulaUsual, formulaCondensada };\n})();", "/* MAT:FIM */")
modelo_p.write_text(modelo, encoding="utf-8", newline="\n")
print("modelo.html atualizado com", len(mat), "caracteres de mat.js e", len(mol), "de mol.js")
