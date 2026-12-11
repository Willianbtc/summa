---
name: summa-aula
description: Dá uma aula visual e interativa sobre um assunto ou uma questão do Summa (HTML autossuficiente com animação, simulação ou esquema), salva em aulas/ com o bloco de metadados summa-aula; também continua uma aula incompleta. Use quando o atleta pedir aula, explicação, "me ensina", "continua a aula", ou depois de errar uma questão.
---

# Aula Summa

Objetivo: o atleta entender de verdade e conseguir fazer na prova, com papel e caneta.

0. **Já existe aula?** Antes de criar, rode `summa aulas --questao <id>` (ou `--taxon <nó>` para um assunto). Se existir, leia o arquivo e **continue/complete** essa aula em vez de refazer do zero: o atleta já pagou por ela. Várias aulas por questão são permitidas quando o enfoque é outro. Aula antiga fora do padrão visual abaixo: ao continuá-la, passe-a para o modelo (mesmo conteúdo, nova forma).
1. Descubra o alvo: uma questão (`summa prompt-estudo <id> --usuario <u>` traz o texto, sem gabarito se ele ainda não respondeu) ou um assunto (spec + `saida/desempenho-*.json`).
2. Método: engenharia reversa da prova. O que a banca cobra → a regra mínima → como pensar na hora → a armadilha → prática.
3. **Didática para iniciante total** (a regra mais importante; ver a seção abaixo): explique como Feynman, para uma pessoa qualquer na rua que nunca ouviu falar do assunto.
4. Crie `aulas/<AAAA-MM-DD>-<assunto>.html` **a partir do modelo** `.claude/skills/summa-aula/modelo.html`: copie o arquivo inteiro e troque só o `<title>`, os metadados e o conteúdo do `<main>`. O `<style>` e o motor do fim já trazem a tipografia, as caixas, o passo a passo, o quiz e o desenho das fórmulas: não os reescreva; o script da sua simulação vai depois do motor. Um arquivo só, sem internet, sem bibliotecas externas; pelo menos um elemento interativo (passo a passo, simulação com controles, linha do tempo, diagrama animado, quiz com correção na hora). Siga o **padrão visual** abaixo.
5. **Sempre** grave no `<head>` o bloco de metadados (formato completo em `FORMATOS.md`, seção "Aula"). É assim que o Summa liga a aula à questão, ao assunto e ao concurso e a mostra ao atleta depois que ele responde:
   ```html
   <script type="application/json" id="summa-aula">
   {"versao":1,"questoes":["<id da questão>","<id inédita 1>"],"pratica":["<id inédita 1>"],"taxons":["<nó da taxonomia>"],"concurso":"<id>",
    "titulo":"...","resumo":"uma frase","estado":"concluida|em-andamento","criada":"AAAA-MM-DD",
    "continuacao":"onde parou / o que falta"}
   </script>
   ```
   Ao **continuar** uma aula, atualize o bloco: `estado`, `continuacao`, `atualizada` (AAAA-MM-DD) e as novas `questoes`/`pratica`/`taxons`. Se a aula antiga não tiver bloco, crie-o.
6. No fim da aula, 3 a 5 questões inéditas no nível da banca. Resolva cada uma do zero, verifique numa segunda passagem e grave-as **também como pacote em `entrada/`** (origem `ia`, comentário que ensina, com as fórmulas na mesma escrita `\( \)`/`\[ \]`) e ponha os ids delas em `questoes` **e** em `pratica` no bloco da aula. **Não crie `prova`** para o treino da aula: o atleta responde pelo botão "Resolver N questões desta aula" (correção na hora). O treino da aula **não conta no rating** (o método acabou de ser ensinado; D-042): ele entra no domínio, na revisão e no progresso da aula. Na aula, peça que ele responda primeiro no Summa e deixe a correção escondida. Mais prática: `summa-gerar-questoes`.
7. **Ensinar de volta**: peça que ele explique a resolução com as próprias palavras e corrija a explicação. Entender não é saber fazer.

A aula revela o gabarito: se o atleta ainda não respondeu a questão, não mostre nem cite a aula antes de ele tentar. Nunca escreva no `summa.db`: a aula é só o arquivo HTML.

## Didática (obrigatória): o atleta é iniciante total

A aula em HTML é para assunto que o atleta ainda não domina (ele errou ou pediu): trate-o como quem aprende pela primeira vez. Nada se presume. Se o prompt do Summa disser que o nível dele no assunto é médio ou forte, encurte o básico e vá ao que ele errou.
- **Palavras simples**, como para uma pessoa qualquer na rua (Feynman: coisa difícil com palavra fácil). Exemplo do dia a dia **antes** da regra; comparação com algo que todo mundo conhece.
- **Nenhum termo sem tradução na hora**: técnico, jurídico ou matemático ("tempestivo, isto é, dentro do prazo"; "montante, ou seja, o valor final com os juros"). Antes de usar um conceito, apresente-o numa frase.
- **Siglas sempre com o significado entre parênteses**, e não só na primeira vez: repita o significado quando a sigla voltar depois de alguns parágrafos ou noutra seção. Ex.: RGPS (Regime Geral de Previdência Social), INSS (Instituto Nacional do Seguro Social), CF (Constituição Federal), LGPD (Lei Geral de Proteção de Dados). Uma caixinha "Siglas desta aula" no começo ajuda, mas não substitui o parêntese no texto.
- **Calma**: um passo de cada vez, sem pular etapa do raciocínio nem da conta, até a que parece óbvia.
- **Repetir é bom**: relembre em poucas palavras o conceito ou a fórmula quando voltarem ("lembra da data focal? é o dia em que juntamos todos os valores") e feche cada seção com um resumo de 2 ou 3 linhas.
- **Perguntas de checagem** curtas ao longo da aula (quiz, "pare e pense", `details.revelar`), não só no fim.
- Tom de professor paciente e animado. Clareza vale mais que brevidade.

## Padrão visual (obrigatório): o caderno da aluna mais caprichada da sala

A beleza faz parte do ensino. Página limpa, o olho descansa e dá vontade de ler. Texto amontoado e
fórmula escrita na linha cansam antes de ensinar.

**Fórmulas: sempre desenhadas, nunca escritas por extenso.** Escreva em LaTeX e o modelo desenha
(MathML nativo do navegador, fonte Cambria Math, sem internet):
- `\( … \)` dentro da frase, só para símbolo ou conta curta: `\(i = 5\%\)`, `\(n = 2\)`.
- `\[ … \]` em destaque, na sua própria linha, para **toda** fórmula com fração, expoente, raiz ou mais de uma operação. A fórmula-chave vai numa `<div class="formula">`, com `<span class="nome">` e a legenda `<dl class="simbolos">` (cada símbolo explicado em palavras).
- Divisão é fração empilhada: `\frac{N}{(1+i)^{n}}`. **Nunca** `N / (1 + i)ⁿ`, `^` ou `**` à vista, sobrescrito Unicode (ⁿ, ²), nem fórmula em `<code>` ou fonte de máquina.
- Conta em vários passos: uma linha por passo, alinhada no sinal de igual (o `&` marca o ponto de alinhamento, `\\` quebra a linha):
  `\[ \begin{aligned} A &= \frac{8.820}{1,05} + \frac{8.820}{1,05^{2}} \\ &= 8.400 + 8.000 \\ &= \boxed{16.400} \end{aligned} \]`
- Números no jeito brasileiro direto na fórmula (`8.820,00`, `1,05`); `\%` para porcentagem; `\text{palavras}` para texto dentro da fórmula; `\boxed{…}` para o resultado; `\underbrace{…}_{\text{nome}}` para apontar um pedaço; `\color{ouro}{…}` (também `certo`, `errado`, `info`) para destacar, com parcimônia.
- Cálculo e física: `\int_{a}^{b} f(x)\,dx`, `\lim_{x\to 0}`, `\frac{\partial f}{\partial x}`, `\nabla`, `\dot{x}`, `f'(x)`, `\vec{F}`, `\begin{pmatrix} … \end{pmatrix}` (também `bmatrix`, `vmatrix`), `\begin{cases} … \end{cases}`; unidade de pé e separada do número por espaço fino: `9,8\,\mathrm{m/s^{2}}`, `6,02\times10^{23}\,\mathrm{mol^{-1}}`, `30^\circ`.
- Química com `\ce{…}`: `\ce{2H2 + O2 -> 2H2O}`, `\ce{N2 + 3H2 <=> 2NH3}`, condição na seta `\ce{CaCO3 ->[\Delta] CaO + CO2 ^}`, estados `(aq) (s) (l) (g)`, precipitado ` v `, isótopo `\ce{^{14}_{6}C}`, ligações `\ce{CH3-CH2-OH}`. **Carga sempre com `^`**: `\ce{Fe^{3+}}`, `\ce{SO4^{2-}}` (sem `^`, o número vira índice: `Fe3+` sai Fe₃⁺); só a carga 1 dispensa: `\ce{NH4+}`, `\ce{Cl-}`. Quadro de Punnett: `\begin{array}{c|cc} & A & a \\ \hline A & AA & Aa \\ a & Aa & aa \end{array}`.
- **Estrutura química desenhada** (nunca imagem da internet nem desenho à mão em SVG): `<div class="molecula" data-smiles="CCCO" data-modo="todas" data-legenda="Propan-1-ol"></div>`. Modos: `bastao` (padrão), `plana` (todos os C e H com traços), `condensada` (H3C–CH2–OH), `linha` (CH3CH2OH), `lewis` (pares de elétrons, os de cada átomo numa cor; `lewis limpa` sem cores), `molecular`, `ligacoes`, `todas`; mais `cores` (O vermelho, N azul) e `kekule`. Bases e anéis com C=O em SMILES de Kekulé (`O=C1NC=CC(=O)N1`); cis/trans com `/ \`; quiralidade com `@`/`@@` (vira cunha). Confira na aula a fórmula molecular desenhada (`molecular`) contra a esperada antes de entregar. Por script: `Summa.molecula("CCO|plana|Etanol")` devolve o HTML.
- Dentro de `\[ … \]` não ponha tags HTML. Em string de JavaScript a barra vai dobrada (`"\\frac{a}{b}"`). Conteúdo criado por script: depois de preencher, chame `Summa.renderizar(elemento)`, ou crie a fórmula com `Summa.tex(fonte, bloco)`.

**Texto que respira.**
- Uma ideia por parágrafo, no máximo 3 linhas. Frases curtas. Corte o que não ensina.
- Seções numeradas (`<h2><span class="n">1</span>…</h2>`), no máximo 7, cada uma com uma ideia central e um título que diz essa ideia.
- Mostre, depois explique: exemplo concreto, fórmula em destaque, uma frase que a traduz.
- Caixas com significado fixo, uma ou duas por seção: `.regra` (ouro: o que decorar), `.dica` (azul: atalho de prova), `.armadilha` (vermelho: erro comum), `.resumo` (verde: fecho). Nada de parede de caixas coloridas.
- Passo a passo em `<ol class="passos">` (um passo por vez); resolução e gabarito em `<details class="revelar">`; enunciado em `.questao`; tabelas dentro de `<div class="tabela">`; simulação em `.painel` com `.controles`.
- Cores e fontes só as do modelo. Espaço em branco é conteúdo: não aperte margens.

Antes de entregar, abra a aula e confira: nenhuma fórmula crua (barra de divisão, `^`, `\frac` à vista, texto amarelo de erro), nenhum parágrafo com mais de 3 linhas, nada espremido.

## No chat

A explicação completa mora na aula, onde as fórmulas ficam bonitas. No chat, conduza: frases curtas,
uma ideia por parágrafo e cada conta na sua própria linha, nunca enfileirada no meio da frase. A
didática acima vale também no chat: siglas explicadas toda vez, nada presumido.
