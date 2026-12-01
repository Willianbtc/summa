---
resumo: Estruturas químicas no Summa (Lewis, plana, condensada, bastão, molecular, cunhas). Desenhista próprio adotado em 01/12/2026 (app/ui/js/lib/mol.js, D-038); comparação com SmilesDrawer, OpenChemLib e RDKit; galeria em ferramentas/galeria-moleculas.html com 90 conferências.
---

# Estruturas químicas no Summa

**Status (01/12/2026):** desenhista próprio **adotado** (o dono pediu "o melhor possível, você
decide"), em `app/ui/js/lib/mol.js`, ligado às telas (`[[mol:…]]`) e às aulas (`data-smiles`).
Decisão: D-038.

## O problema

MathML (o `mat.js`) desenha fórmula em linha: `\ce{CH3-CH2-OH}`, `\ce{2H2 + O2 -> 2H2O}`. Não
desenha estrutura: Lewis, fórmula plana, bastão, anel de benzeno, glicose, base nitrogenada.
Para isso é preciso ler a molécula, achar os anéis, calcular posições em 2D e desenhar em SVG.

Restrições do Summa: sem internet, CSP só `'self'` (nada de CDN; WebAssembly exigiria abrir a CSP),
aula é **um arquivo HTML só** (o desenhista vai embutido nela, como o `mat.js`), tema noite/papel.

## Por que próprio, e não biblioteca

| | Desenhista próprio (`mol.js`) | SmilesDrawer | OpenChemLib JS | RDKit.js (MinimalLib) |
|---|---|---|---|---|
| Versão | do Summa | 2.4.2 | 9.26.0 | 2026.9.3 |
| Licença | do Summa | MIT | BSD-3-Clause | BSD-3-Clause |
| Tamanho | ~51 KB sem minificar | 197 KB minificado | 1,1 MB + `resources.json` 1,35 MB | 7,5 MB de `.wasm` + 106 KB |
| Roda com a CSP atual | sim | sim (JS puro) | provavelmente (não conferido) | **não**: WebAssembly pede `'wasm-unsafe-eval'` |
| Embutir em cada aula | sim (como o `mat.js`) | pesado | inviável | inviável |
| Lewis com pares de elétrons | **sim** | não | não | não |
| Fórmula plana (todos os H), condensada | **sim** | não | não | não |
| Bastão, anéis fundidos, aromáticos, cargas | sim | sim | sim | sim |
| Cunhas (estereoquímica) | sim (conferidas por R/S) | sim | sim | sim |

Tamanhos e licenças lidos no unpkg/GitHub em 01/12/2026. O que decidiu: nenhuma biblioteca desenha
as formas que caem em prova no ensino médio (Lewis com elétrons de cada átomo, fórmula plana com os
H em cima e embaixo, condensada H3C–CH2–OH); elas só fazem bastão. E o bastão do desenhista próprio
saiu certo em todas as moléculas testadas, inclusive colesterol.

## O que o desenhista faz

- **Lê SMILES**: B C N O P S F Cl Br I e aromáticos, colchetes com isótopo/H/carga, ligações
  `- = # :`, ramos, anéis (`1`–`9`, `%nn`), partes com `.` (sal), cis/trans com `/ \`, `@`/`@@`.
  Anel aromático minúsculo vira Kekulé quando a forma pede duplas (plana, Lewis).
- **Lewis**: pares compartilhados entre os átomos (2, 4 ou 6 pontos), pares isolados nos lados
  livres, elétrons de cada átomo numa cor (vizinhos sempre de cores diferentes), par compartilhado
  destacado; íon entre colchetes com a carga (Na⁺ [:Cl:]⁻, [NH₄]⁺); carga formal em molécula neutra
  (CO). `lewis limpa`: tudo na cor do texto, como no livro de propanol.
- **Plana**: todos os C e H com traços; cadeia reta com os H em cima e embaixo (H–C–C–O–H),
  =CH2 a 120°, cis/trans com a dupla deitada e H3C dos dois lados, anel como polígono.
- **Condensada**: H3C–CH2–CH2–OH com traços e ramo embaixo; **linha**: CH3CH2OH, CH3COOH, HCOOH,
  CH3CH(CH3)CH3, CH3COO⁻Na⁺.
- **Bastão**: zigue-zague de 120°, tripla reta, anéis regulares fundidos, substituinte no maior vão
  livre, ramos sobrepostos desembaraçados, cunha cheia ou tracejada pela quiralidade escrita.
- **Molecular** como nos livros (C4H10O, NH3, HCN, H2SO4, NaCl, CO3²⁻) e **ligações** ("1 simples e
  1 tripla").

## Conferência

`ferramentas/galeria-moleculas.html`: **90 de 90** conferências certas.
- A tabela das imagens do dono (H₂, Cl₂, O₂, N₂, H₂O, NH₃, CH₄, HCN, CH₂O, CO₂): fórmula molecular,
  Lewis, plana e tipos de ligação.
- Fórmula molecular calculada contra a esperada em todas as funções orgânicas do ensino médio,
  biomoléculas (glicose, frutose, aminoácidos, as cinco bases), íons e moléculas de vestibular.
- Cunhas lidas do desenho como um químico lê (cheia para fora, tracejada para dentro) e conferidas por
  R/S com a prioridade de CIP: L-alanina S, D-alanina R, ácido L-lático S, D-gliceraldeído R.
- Conferido no navegador um a um. Defeitos achados e corrigidos no caminho: ramos do ácido cítrico
  sobrepostos, metila angular do colesterol dentro do anel, cis e trans iguais na plana (e um
  espelhamento que trocava cis por trans), carga do carbonato caindo no índice.

## Como se escreve

- Questão e comentário: um parágrafo só com `[[mol:SMILES|modos|legenda]]` (FORMATOS.md).
- Aula: `<div class="molecula" data-smiles="CCO" data-modo="plana" data-legenda="Etanol"></div>`
  (habilidade `summa-aula`); por script, `Summa.molecula("CCO|plana|Etanol")`.
- Trava de verdade: a IA confere a fórmula molecular desenhada contra a esperada (SMILES errado
  desenha outra molécula).

## Anki (baralho de funções orgânicas)

`svgMolecula(smiles, { modo })` devolve SVG em texto: um script no navegador gera um `.svg` por
molécula (bastão, plana, condensada) para a pasta de mídia do Anki, e cada cartão leva
`<img src="etanol-plana.svg">`. A lista da galeria é o ponto de partida do baralho.

## O que falta (plano)

1. Haworth e Fischer como modelos fixos (glicose α e β, frutose, aminoácidos em Fischer).
2. Geometria molecular (VSEPR: angular, piramidal, trigonal) como forma própria; hoje Lewis e plana
   usam o arranjo dos livros (H–O–H reto, NH₃ em T).
3. Anéis em ponte (cânfora) e moléculas muito grandes: o arranjo é simples e pode encostar.
4. `summa validar` conferindo no Rust a fórmula molecular de cada `[[mol:…]]` contra uma esperada.
