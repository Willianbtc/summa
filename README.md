<p align="center"><img src="marca/png/summa-logo-horizontal-1600.png" alt="Summa" width="560"></p>

# Summa — treino por questões para concurso público

O Summa trata o estudante como um **atleta de elite**: ele resolve questões, revisa e simula; a
comissão técnica (o Summa + a IA do próprio estudante) cuida do resto — medir, prever,
agendar, gerar questões, corrigir discursivas e dar aula.

- **Ranqueado justo**: visual de liga (Ferro → Desafiante → **Summa**), régua fixa como a do xadrez. Rating = limite inferior de 84% de confiança; só a 1ª resposta a cada questão conta. [Detalhes](docs/RANQUEADO.md)
- **Medida científica**: Teoria de Resposta ao Item + filtro de Kalman por nó de uma taxonomia canônica — o que você aprende num concurso vale nos outros.
- **Chance de aprovação**: Monte Carlo da prova pela regra da banca (mínimos, eliminatórias, errada anula certa): eliminado / habilitado / reserva / vaga imediata, 1º lugar, gabaritar. Hoje e no dia da prova.
- **Onde o estudo rende mais**: cada assunto ordenado pelo ganho na chance de aprovação.
- **FSRS-6** por questão, com o dia da prova como alvo (e data fictícia conservadora quando não há data).
- **Modos**: questão ranqueada adaptativa, simulado, sob medida, pontos fracos, revisão, treino com super filtro, cadernos.
- **Qualquer questão**: múltipla escolha, certo/errado, discursiva, redação (correção pela sua IA com retorno estruturado).
- **Qualquer concurso**: o edital é um JSON (spec). O repositório traz o programa, não questões: o banco entra por pacotes JSON (a sua IA gera) ou pelo importador do site Órbita.
- **Feito para quem usa IA** (Claude Code): pasta do atleta com `CLAUDE.md`, formatos, 5 habilidades prontas e a linha de comando `summa`.
- **Foco**: pomodoro, respiração (suspiro cíclico, quadrada, 4-7-8), meditação, tela cheia.
- **Local e privado**: tudo num SQLite na sua pasta, com backup diário. Vários usuários no mesmo computador.

## Baixar
- **Programa (Windows 10 e 11):** o instalador `Summa_x.y.z_x64-setup.exe` está em [Releases](https://github.com/Willianbtc/summa/releases/latest). Para saber das versões novas, use *Watch → Custom → Releases* aqui no GitHub.
- **Questões:** pacotes prontos (provas oficiais e questões inéditas) na página de [simulados do site Órbita](https://wmec.willian300801.workers.dev/simulados.html#summa). No Summa: *IA e pasta → Importar arquivo .json*.

## Começar (código)
```powershell
cargo run --release -p summa-app          # o app
cargo run --release -p summa-cli -- ajuda # a linha de comando
cargo test -p summa-motor -p summa-nucleo # os testes
```
Requisitos: Rust (MSVC) e o WebView2 (já vem no Windows 11).

## Documentação
| | |
|---|---|
| [Como funciona](docs/COMO-FUNCIONA.md) | o programa inteiro, algoritmo por algoritmo (comece por aqui) |
| [Visão e princípios](docs/VISAO.md) | o objetivo e o que não se quebra |
| [Arquitetura](docs/ARQUITETURA.md) | camadas, fluxos, como acrescentar |
| [Ranqueado](docs/RANQUEADO.md) | por que o rating é justo |
| [Ciência](docs/pesquisa/CIENCIA.md) | a evidência por trás de cada recurso |
| [Avaliação](docs/pesquisa/AVALIACAO.md) | o que está bom, o que falta e em que ordem fazer |
| [Formatos](docs/FORMATOS.md) | o que entra no Summa (para humanos e IA) |
| [Roteiro](docs/ROTEIRO.md) | o que está feito e o que vem |
| [Decisões](docs/decisoes/DECISOES.md) | cada escolha e o porquê |
| [Marca](marca/MARCA.md) | nome, símbolo, cores |

## Licença
[AGPL-3.0-or-later](LICENSE): use, estude, modifique e redistribua à vontade; versões modificadas (inclusive oferecidas como serviço na internet) precisam continuar abertas. Concebido e dirigido por Willian Wallace.
