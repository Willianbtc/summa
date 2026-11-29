# Marca Summa

## Nome
**Summa** — latim para *o mais alto, o total*.
- *Summa cum laude*: a maior honra acadêmica.
- *Summa Theologiae*: Santo Tomás de Aquino ordenou todo o conhecimento num só edifício — o Summa ordena todo o treino num só sistema.
- Σ (sigma maiúsculo): o símbolo da soma. A nota é uma soma; cada questão conta.
- Lê-se igual em português, inglês e espanhol: serve ao mundo.

## Símbolo
Um **Σ** geométrico com as pontas das barras cortadas em ângulo (lâmina forjada, movimento para a
frente) e um **diamante dourado** na abertura do Σ: o ponto mais alto, a meta, o 1º lugar. A
ponta do Σ aponta para o diamante — toda a soma de esforço mira um alvo.

## Cores
| Nome | Hex | Uso |
|---|---|---|
| Ônix | `#0A0B0D` | fundo |
| Grafite | `#121418` / `#171A1F` | superfícies |
| Marfim | `#F2EFE8` | Σ, texto principal |
| Ouro Summa | `#D9A441` (claro `#F3CD74`, escuro `#9C6F22`) | só conquista: diamante, faixa, nº 1, botão principal |
| Certo / Errado | `#3DBE84` / `#EF5350` | feedback |

Regra: o dourado é escasso. Se tudo é dourado, nada é conquista.

## Tipografia
- Números e rótulos: **Bahnschrift** (DIN; instrumento técnico, já vem no Windows).
- Texto: **Segoe UI Variable**.
- Wordmark: letras próprias, geométricas, de traço único (S, U, M, A desenhados no SVG; não é fonte).

## Voz
Séria, precisa, de comissão técnica. Números com incerteza. Nada de "você é incrível!". O atleta
quer a verdade e o próximo passo.

## Arquivos (fonte única = SVG; PNG/ICO gerados por `cargo run --release -p summa-ferramenta-marca`)
| Arquivo | Uso |
|---|---|
| `summa-simbolo.svg` / `summa-simbolo-fundo-claro.svg` | símbolo |
| `summa-icone.svg` / `summa-icone-pequeno.svg` | ícone do app (o pequeno, sem moldura, para ≤ 48 px) |
| `summa-logo-horizontal*.svg` | logo com nome e assinatura "CONCURSO PÚBLICO · NOTA MÁXIMA" |
| `summa-perfil.svg` / `summa-perfil-com-nome.svg` | foto de perfil quadrada (WhatsApp, redes): símbolo dentro do círculo de recorte |
| `png/` | versões em PNG (1024, 1600 px; perfil 1080 px) |
| `previa.html` | prancha de prévia (abrir com `summa servir --ui marca`) |
