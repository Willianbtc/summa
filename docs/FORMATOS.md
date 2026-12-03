# Formatos do Summa (para humanos e para a IA)

Tudo o que entra no Summa é um arquivo `.json` solto na pasta `entrada/` da pasta do atleta
(o programa importa sozinho em até 5 segundos) ou passado à linha de comando
`summa importar <arquivo>`. Arquivo recusado vai para `entrada/com-erro/` com um `.erro.txt`
explicando o motivo.

Regras gerais:
- Codificação UTF-8. Texto puro: pode usar `**negrito**`, quebras de linha `\n`, parágrafos (linha em branco, `\n\n`) e tabelas simples com `|`. Nada de HTML.
- **Fórmulas** (enunciado, alternativas, comentário): escreva em LaTeX que o Summa desenha de verdade (frações empilhadas, expoentes, raízes). `\(…\)` dentro da frase, para símbolo ou conta curta; `\[…\]` sozinho num parágrafo (linha em branco antes e depois) para a fórmula em destaque. Números no jeito brasileiro (`8.820,00`, `1,05`), `\%`, `\text{…}`, `\boxed{…}`; contas em vários passos alinhadas com `\begin{aligned} … &= … \\ … \end{aligned}`. Também: matrizes (`pmatrix`, `bmatrix`, `vmatrix`), `cases`, `array` com `\hline` (quadro de Punnett), integrais, limites, derivadas (`\frac{d}{dx}`, `\partial`, `\nabla`, `\dot{x}`, `f'(x)`), unidades de pé com espaço fino (`9,8\,\mathrm{m/s^{2}}`), `30^\circ` e química com `\ce{…}` no jeito do mhchem (`\ce{2H2 + O2 -> 2H2O}`, `\ce{N2 + 3H2 <=> 2NH3}`, `\ce{CaCO3 ->[\Delta] CaO + CO2 ^}`, `\ce{^{14}_{6}C}`); **carga sempre com `^`** (`\ce{Fe^{3+}}`, `\ce{SO4^{2-}}`; só a carga 1 dispensa: `\ce{NH4+}`). Nunca divisão com `/` nem expoente com `^` à vista no texto corrido. `R$` fica fora da fórmula. **No arquivo JSON toda barra vai dobrada**: `"comentario": "Traga a valor presente:\n\n\\[ A = \\frac{N}{(1+i)^{n}} \\]\n\nDepois some."`.
- Imagem: uma linha `[[img:midia/<pasta>/<arquivo>.png]]` no começo de um bloco do enunciado ou do texto-base (o caminho é relativo à pasta do atleta). Coloque o arquivo em `midia/`.
- **Estrutura química** (fórmula em bastão, plana, Lewis…): um parágrafo só com `[[mol:SMILES|modos|legenda]]`, que o Summa desenha. Ex.: `[[mol:CCO|plana|Etanol]]`, `[[mol:CC(=O)O]]` (sem modo = bastão), `[[mol:CCCO|todas|Propan-1-ol]]`. Modos (um ou mais, separados por espaço): `bastao`, `plana` (todos os C e H com traços), `condensada` (H3C–CH2–OH), `linha` (CH3CH2OH), `lewis` (elétrons de cada átomo numa cor; `lewis limpa` sem cores), `molecular`, `ligacoes` ("2 simples e 1 dupla"), `todas`; e `cores` (heteroátomo colorido), `kekule` (anel aromático com duplas). SMILES de Kekulé para bases e anéis com C=O (`O=C1NC=CC(=O)N1`), minúsculo para aromático com círculo (`c1ccccc1`); `/ \` para cis/trans (`C/C=C\C`), `@`/`@@` para quiralidade (vira cunha); sal com `.` (`[Na+].[Cl-]`). Confira a fórmula molecular que o desenho mostra (`molecular`) contra a esperada: SMILES errado desenha outra molécula.
- **Id nunca muda depois de importado** (as respostas apontam para ele). Importar de novo o mesmo id **atualiza** a questão (corrigir gabarito, comentário etc.).
- Ids: letras, números, `-`, `_`, `.`, `:`. Prefixe com o concurso e a origem: `tp26-ia-crase-001`.

## 1. Pacote de questões

```json
{
  "summa": 1,
  "tipo": "pacote",
  "id": "tp26-ia-crase-2026-11-29",
  "concurso": "tp26-adm",
  "textos": [
    {"id": "t1", "titulo": "Texto-base", "conteudo": "Parágrafo 1...\n\nParágrafo 2...", "fonte": "Texto inédito"}
  ],
  "questoes": [
    {
      "id": "tp26-ia-crase-001",
      "tipo": "me",
      "disciplina": "lp",
      "assunto": "lp-crase",
      "taxon": "lp.sintaxe.crase",
      "texto": "t1",
      "enunciado": "Assinale a alternativa em que o acento grave está correto.",
      "alternativas": {"A": "...", "B": "...", "C": "...", "D": "...", "E": "..."},
      "correta": "C",
      "comentario": "Por que C; por que o distrator mais tentador engana; a regra.",
      "base": "Regência do verbo referir-se",
      "origem": "ia",
      "banca": "Cesgranrio",
      "ano": 2026,
      "dificuldade": "dificil"
    }
  ],
  "provas": [
    {"id": "tp26-ia-sim-07", "titulo": "Simulado inédito 07", "duracao_min": 240, "questoes": ["tp26-ia-crase-001"]}
  ]
}
```

| Campo | Regra |
|---|---|
| `tipo` | `me` múltipla escolha (2 a 6 alternativas) · `ce` certo/errado (`correta` = `C` ou `E`) · `disc` discursiva · `red` redação |
| `disciplina`, `assunto` | ids da **spec** do concurso (ver `summa concursos` ou a spec em `concursos/`). Sem eles a questão não entra na previsão do concurso |
| `taxon` | nó da taxonomia canônica (ex.: `lp.sintaxe.crase`); faz o conhecimento valer para todos os concursos. Lista: `summa taxonomia` |
| `origem` | `oficial` (prova real da banca) · `professor` (curso/cursinho) · `ia` (gerada por IA) · `adaptada`. **Nunca** chame de oficial o que não é |
| `banca`, `ano`, `orgao`, `cargo`, `prova` | aparecem durante a questão (nas oficiais, o cargo é obrigatório) |
| `dificuldade` | `facil` · `media` · `dificil`: é a dificuldade que o modelo usa (b = −1, 0, +1 logit). Marque de verdade, comparando com as oficiais do assunto; tudo `media` apaga a diferença entre acertar fácil e acertar difícil |
| `comentario` | obrigatório nas questões de IA: por que a certa é certa, o distrator mais tentador e a base |
| `distratores` | recomendado nas de IA: o equívoco de **cada alternativa errada**, num rótulo curto e reutilizável: `{"A": "aplica juros simples no regime composto", "D": {"rotulo": "esquece de converter a taxa", "explica": "..."}}`. A correta não entra. Aparece ao atleta só depois de responder ("a armadilha em que você caiu") e o Summa conta as armadilhas que se repetem |
| `anulada` | `true` = vale ponto para todos (ou é desconsiderada, conforme a spec) |
| `texto` | id de um texto-base do mesmo pacote |
| Discursiva/redação | `max` (nota máxima), `rubrica` (critérios da banca), `espelho` (padrão de resposta, só aparece depois de responder), `linhas` |

`provas` cria simulados fixos (a ordem da lista é a numeração). Também é aceito o formato de
caderno do site Órbita (`{"id", "concurso", "tipo": "prova"|"banco", "questoes": [...]}`).

Dois tipos auxiliares, usados nos pacotes que o site Órbita oferece para baixar (uma lista
`[taxonomia, spec, midias, cadernos...]` num arquivo só):
- `{"summa": 1, "tipo": "taxonomia", "nos": [{"id", "pai", "nome", "nivel"}]}`: árvore canônica de assuntos.
- `{"summa": 1, "tipo": "midias", "arquivos": {"midia/<pasta>/<arquivo>.png": "<base64>"}}`: imagens
  embutidas, gravadas na pasta do atleta. Só caminhos dentro de `midia/` e só png, jpg, gif ou webp.

## 2. Spec de concurso (o edital como dado)

Um arquivo com `id` e `disciplinas` (e sem `questoes`). Modelo completo: qualquer arquivo em
`concursos/` da pasta do atleta. Campos principais:

```json
{
  "id": "inss-tss-2027",
  "nome": "INSS 2027 · Técnico do Seguro Social",
  "curto": "INSS 2027",
  "banca": "Cebraspe",
  "cargo": "Técnico do Seguro Social",
  "data_prova": null,
  "duracao_min": 210,
  "formato": {"tipo": "ce", "alternativas": 2},
  "pontuacao": {"certa": 1, "errada": -1, "branco": 0},
  "anuladas": "ponto",
  "blocos": [{"id": "gerais", "nome": "Conhecimentos Gerais", "disciplinas": ["lp", "etica"], "minimo": 10}],
  "eliminatorias": [{"tipo": "minimo_total", "minimo": 36}],
  "classificacao": {"corte": 0.72, "corte_sd": 0.06, "primeiro": 0.9, "primeiro_sd": 0.03, "fonte": "estimativa"},
  "peso_historico": 0.5,
  "disciplinas": [
    {"id": "lp", "nome": "Língua Portuguesa", "questoes": 20, "peso": 1,
     "assuntos": [{"id": "lp-interpretacao", "nome": "Interpretação", "questoes": 6, "historico": 5.5, "incidencia": "alta", "edital": "LP 1"}]}
  ],
  "redacao": {"pontos": 100, "minimo": 50, "classifica": true}
}
```

- `data_prova: null` → o Summa usa uma **data fictícia conservadora** (90 dias depois de você escolher o concurso, nunca menos de 45 dias à frente).
- `classificacao` (nota de corte e do 1º lugar como fração da nota máxima) é o número que mais mexe na chance de aprovação: recalibre com o resultado oficial.
- `eliminatorias`: `zero` (zerar disciplina), `minimo_total`, `minimo_disciplina` (com `disciplina`); `minimo` em pontos ou `fracao`.
- `classificacao.portao` (opcional): etapa antes da classificação final medida num bloco, ex. Transpetro 2026: `{"bloco": "especificos", "nome": "Fase 1: Específicos", "corte": 0.74, "corte_sd": 0.07, "fonte": "..."}` (fração dos pontos do bloco). `corte`, `imediatas`, `primeiro` e `portao.corte` são **estimativas**: diga a fonte e o polo/modalidade; a tela mostra a meta conservadora (90% acima do corte).
- `redacao`: `pontos`, `minimo`, `classifica` (soma na classificação?); opcionais `prior_media` e `prior_sd` (fração da nota máxima) para o nível suposto antes de qualquer redação corrigida.
- `regras_fonte`: o subitem do edital de cada regra. **Confira no edital**; não escreva regra de memória.

## 3. Correção de discursiva ou redação

O Summa gera o prompt (botão "Copiar prompt de correção"). A IA devolve, no fim, um bloco:

```
<<<SUMMA
{"summa_correcao": 1, "resposta": 123, "questao": "id", "nota": 7.5, "max": 10,
 "criterios": [{"nome": "Conteúdo", "nota": 4.5, "max": 6, "comentario": "..."}],
 "desvios": [{"tipo": "gramatica", "trecho": "...", "correcao": "..."}],
 "metas": ["...", "...", "..."], "resumo": "..."}
SUMMA>>>
```

Cole a resposta inteira da IA no Summa (ele acha o bloco) ou salve o JSON em
`entrada/correcao-<resposta>.json`.

**Redação escrita fora do Summa** (no papel, tema dado pela IA): sem `resposta`, use
`"usuario": <id>`, um `"questao"` livre (ex.: `redacao-20261201`) e `"tipo": "redacao"`, com
`"max"` igual à nota máxima da banca (100 no BB e na Caixa). Toda redação corrigida entra na
estimativa do seu nível de redação, que pesa na chance de aprovação dos concursos com redação.

## 3b. Dificuldade das questões (pacote `dificuldades`, D-046)

A IA classifica a dificuldade de questões que já estão no banco, pelo protocolo da habilidade
`summa-dificuldade` (`summa prompt-dificuldade --concurso X` gera o lote):

```json
{"summa": 1, "tipo": "dificuldades", "protocolo": "ancoras-1", "autor": "claude-opus-5-5",
 "itens": [{"questao": "tp26-prova-2023-q16", "nivel": 3, "porque": "2 passos (equação com tempo); armadilha: A esquece os 30 min"}]}
```

- `nivel`: inteiro de 1 (muito fácil, ~82% de acerto do candidato médio) a 5 (muito difícil,
  ~38%); 3 é a questão média da banca. Vira a dificuldade da TRI: (nível − 3) × 0,6 logit.
- `autor`: quem classificou. O mesmo autor de novo substitui; autores diferentes somam (média).
- `protocolo`: hoje só `ancoras-1`. Régua nova terá outro nome (níveis de réguas diferentes não se misturam).
- Ordem da dificuldade usada no cálculo: calibrada pelas respostas (quando houver 5+) > esta
  classificação > `b0` > rótulo `dificuldade`. A classificação fica numa tabela própria
  (sobrevive à reimportação da questão) e vai no pacote inicial do programa.
- O Summa audita: `summa dificuldades --concurso X --usuario N` e `numeros.auditoria_dificuldade`
  do relatório comparam o erro das previsões (Brier) com e sem a classificação.

## 4. Aula (`aulas/*.html`) com metadados

Aula é um arquivo HTML único em `aulas/` (sem internet, sem bibliotecas externas). Para o Summa
ligar a aula a questões, assuntos e concursos, ela traz no `<head>` **um** bloco de metadados:

```html
<script type="application/json" id="summa-aula">
{"versao": 1,
 "questoes": ["tp26-prova-2018-q55"],
 "taxons": ["mat.financeira.desconto"],
 "concurso": "tp26-adm",
 "titulo": "Data focal e desconto racional composto",
 "resumo": "Uma frase: o que a aula ensina.",
 "estado": "em-andamento",
 "criada": "2026-11-29",
 "atualizada": "2026-11-30",
 "continuacao": "Onde parou / o que falta (ex.: faltam as 3 questões inéditas)."}
</script>
```

| Campo | Regra |
|---|---|
| `questoes` | ids das questões que a aula explica. Com o id, o Summa deduz pelo banco o concurso, o assunto e o nó da taxonomia que faltarem |
| `taxons` | nós da taxonomia (`summa taxonomia`); úteis em aula de assunto, sem questão |
| `concurso` | id do concurso (ou `concursos`: lista) |
| `estado` | `concluida` · `em-andamento` |
| `pratica` | ids das questões inéditas de **treino** da aula (também em `questoes`). Não contam no rating quando respondidas depois de a aula estar na pasta, e a ranqueada não as sorteia (D-042). Sem este campo, o Summa trata como treino as de origem `ia` listadas em `questoes` |
| `continuacao` | o que ainda falta; o botão "Continuar com a IA" manda a IA seguir daqui |
| `criada`, `atualizada` | `AAAA-MM-DD` |

Todos os campos são opcionais; o bloco precisa ser JSON válido (se não for, a tela mostra
"metadados com erro" e o motivo). Aula sem bloco continua na biblioteca, como "sem vínculo".
Ao continuar uma aula, **atualize o bloco** (estado, continuacao, atualizada, novas questões).

A aula contém o gabarito: o Summa só a oferece depois de o atleta responder a questão (no
simulado, depois de finalizar). O que o atleta pratica na aula entra no Summa como questões:
as inéditas do fim da aula, depois de verificadas, vão também como pacote em `entrada/`
(origem `ia`). A aula nunca escreve no banco.

Ver: `summa aulas [--questao X] [--concurso X] [--taxon T] [--estado E]` e
`summa prompt-aula <arquivo.html>`.

## 5. O que o Summa escreve para a IA ler

`summa desempenho --usuario <id> --concurso <id>` grava `saida/desempenho-<usuario>-<concurso>.json`:
rating, faixa, previsão hoje e no dia da prova, domínio por assunto, onde o estudo rende mais,
revisões vencidas, metacognição, erros recentes com causa e certeza, plano do dia.
