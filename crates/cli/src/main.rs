//! `summa` — linha de comando do Summa, feita para a IA do estudante (Claude Code) e para
//! quem gosta de terminal. Usa a mesma pasta do atleta e o mesmo núcleo do app.

use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::path::PathBuf;
use summa_nucleo::{pasta, Banco};

const AJUDA: &str = r#"summa — linha de comando do Summa (treino por questões para concurso público)

USO: summa <comando> [opções]          (pasta do atleta: --pasta <dir>, ou SUMMA_PASTA, ou a escolhida no app)

  versao                                 versão do programa, do modelo e do esquema do banco
  info                                   visão geral: pasta, usuários, concursos, questões
  usuarios                               lista os usuários
  novo-usuario <nome>                    cria um usuário
  concursos                              concursos e ids
  concurso-ativo --usuario N <concurso>  muda o concurso ativo do usuário
  spec <concurso>                        spec completa (JSON)
  data-prova <concurso> <AAAA-MM-DD|nenhuma>
  taxonomia                              árvore canônica de assuntos (id, nome, nº de questões)
  provas [--concurso X]                  simulados fixos
  desempenho --usuario N --concurso X    análise completa (grava saida/desempenho-N-X.json)
  rating --usuario N --concurso X        rating e faixa
  revisao --usuario N                    questões vencidas hoje (FSRS)
  tutor --usuario N [--concurso X] [--n 10]
                                         o que estudar agora: assuntos do que mais rende ao que menos
                                         rende por minuto, com o porquê (o mesmo tutor do modo Fluxo)
  relatorio --usuario N [--periodo dia|semana|mes|ano|dias|tudo] [--n 30] [--data AAAA-MM-DD]
                                         horas de estudo (sem contar o mesmo minuto duas vezes), hora do dia,
                                         rotina, pausas e motivos, foco contínuo, questões, rating no período
  descobertas --usuario N                o que funciona para você: acerto acima do esperado por hora do dia,
                                         cansaço, foco, respiração (com intervalo de 90%)
  bosque --usuario N                     uma árvore por bloco de foco (espécie = disciplina, tamanho = minutos)
  laboratorio                            atletas simulados: compara a escolha do tutor com outras
                                         (aleatória, edital, pontos fracos, ordem antiga, oráculo)
  importar <arquivo.json|pasta>...       importa pacotes, specs ou correções
  importar-entrada                       processa a pasta entrada/
  importar-orbita <site/dados>           importa o banco do site Órbita (questões, specs, taxonomia, imagens)
  validar <arquivo.json>                 confere sem gravar
  esquema                                exemplo de pacote de questões
  prompt-estudo <questao> [--usuario N] [--modo chat|code]
                                         aula de engenharia reversa (sem gabarito se ainda não respondeu);
                                         --modo chat = para IA gratuita no navegador (padrão: code)
  prompt-treinador --usuario N [--concurso X] [--modo chat|code]
                                         pedido ao treinador (chat leva o resumo do desempenho dentro)
  prompt-correcao <resposta>             prompt de correção de discursiva/redação
  dificuldades --concurso X [--usuario N]
                                         quanto do edital tem dificuldade classificada pela IA (e, com
                                         --usuario, se a classificação ajuda a prever o acerto dele)
  prompt-dificuldade --concurso X [--disciplina D] [--taxon T] [--limite 25] [--refazer]
                                         protocolo para a IA classificar a dificuldade de um lote
                                         (TRAZ GABARITOS: não mostre ao atleta)
  aulas [--questao X] [--concurso X] [--taxon T] [--assunto A] [--texto T] [--estado E]
                                         biblioteca de aulas/ (com metadados summa-aula); estado: concluida|em-andamento|sem-vinculo
  prompt-aula <arquivo.html> [--usuario N] [--modo chat|code]
                                         prompt para continuar uma aula (chat leva o texto da aula dentro)
  buscar [--concurso X] [--texto T] [--taxon T] [--limite N]
  questao <id>                           questão com gabarito (cuidado: revela a resposta)
  reportes [--todos]                     questões reportadas pelo atleta (corrija e reimporte o mesmo id)
  backup                                 cópia do banco em backups/
  pacote-inicial [--trazer]              o pacote de questões e aulas que vem com o programa; --trazer copia o que falta
  gerar-semente <destino>                monta o pacote inicial a partir desta pasta (sem dados de usuário; para publicar)
  servir [--porta 8790] [--ui app/ui]    servidor local das telas (desenvolvimento e testes no navegador)
"#;

struct Args {
    pos: Vec<String>,
    opts: std::collections::HashMap<String, String>,
}

fn ler_args() -> Args {
    let mut pos = Vec::new();
    let mut opts = std::collections::HashMap::new();
    let mut it = std::env::args().skip(1).peekable();
    while let Some(a) = it.next() {
        if let Some(k) = a.strip_prefix("--") {
            let v = match it.peek() {
                Some(n) if !n.starts_with("--") => it.next().unwrap(),
                _ => "1".into(),
            };
            opts.insert(k.to_string(), v);
        } else {
            pos.push(a);
        }
    }
    Args { pos, opts }
}

fn imprimir(v: &Value) {
    println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
}

fn main() {
    if let Err(e) = rodar() {
        eprintln!("erro: {e:#}");
        std::process::exit(1);
    }
}

fn rodar() -> Result<()> {
    let a = ler_args();
    let cmd = a.pos.first().map(String::as_str).unwrap_or("ajuda");
    if matches!(cmd, "ajuda" | "help" | "-h") {
        print!("{AJUDA}");
        return Ok(());
    }
    if cmd == "esquema" {
        imprimir(&summa_nucleo::importar::exemplo_pacote());
        return Ok(());
    }
    if cmd == "laboratorio" {
        // D-049: o Summa testa a própria escolha contra um modelo de aprendizagem diferente do dele
        println!("Laboratório de atletas simulados: questões certas (em 60) na prova sintética.");
        println!("\"tutor−esta\" > 0 = o tutor ganhou; ± = erro padrão da diferença pareada.");
        for c in summa_motor::laboratorio::cenarios_padrao() {
            println!("
== {} ==", c.nome);
            for x in summa_motor::laboratorio::comparar(&c) {
                println!("  {:26} inicial {:5.2}  final {:5.2}  ganho {:+5.2}  tutor−esta {:+5.2} ± {:.2}", x.politica, x.inicial, x.final_, x.ganho, x.tutor_menos_esta, x.ep);
            }
        }
        return Ok(());
    }
    if matches!(cmd, "versao" | "--version" | "-V") {
        imprimir(&summa_nucleo::versao());
        return Ok(());
    }
    let dir = a
        .opts
        .get("pasta")
        .map(PathBuf::from)
        // rodando de dentro da pasta do atleta (./summa.exe): usa ela
        .or_else(|| std::env::current_dir().ok().filter(|c| c.join("summa.db").exists()))
        .or_else(pasta::pasta_configurada)
        .unwrap_or_else(pasta::pasta_padrao);
    let mut b = Banco::abrir(&dir)?;
    let usuario = |a: &Args| -> Result<i64> {
        a.opts.get("usuario").ok_or_else(|| anyhow!("falta --usuario <id> (veja: summa usuarios)"))?.parse().map_err(|_| anyhow!("--usuario precisa ser número"))
    };
    let concurso = |a: &Args, b: &Banco| -> Result<String> {
        if let Some(c) = a.opts.get("concurso") {
            return Ok(c.clone());
        }
        if let Some(u) = a.opts.get("usuario").and_then(|u| u.parse::<i64>().ok()) {
            if let Some(c) = b.usuario(u)?.concurso_ativo {
                return Ok(c);
            }
        }
        bail!("falta --concurso <id> (veja: summa concursos)")
    };
    match cmd {
        "info" => {
            let mut v = b.estatisticas()?;
            v["versao"] = summa_nucleo::versao();
            v["pasta"] = json!(dir.to_string_lossy());
            v["usuarios_lista"] = json!(b.listar_usuarios()?);
            v["concursos_lista"] = json!(b.listar_concursos()?);
            imprimir(&v);
        }
        "usuarios" => imprimir(&json!(b.listar_usuarios()?)),
        "novo-usuario" => {
            let nome = a.pos.get(1).ok_or_else(|| anyhow!("uso: summa novo-usuario <nome>"))?;
            imprimir(&json!({"id": b.criar_usuario(nome, None)?}));
        }
        "concursos" => imprimir(&json!(b.listar_concursos()?)),
        "concurso-ativo" => {
            let c = a.pos.get(1).ok_or_else(|| anyhow!("uso: summa concurso-ativo --usuario N <concurso>"))?;
            b.definir_concurso_ativo(usuario(&a)?, c)?;
            println!("ok");
        }
        "spec" => imprimir(&b.spec_json(a.pos.get(1).ok_or_else(|| anyhow!("uso: summa spec <concurso>"))?)?),
        "data-prova" => {
            let c = a.pos.get(1).ok_or_else(|| anyhow!("uso: summa data-prova <concurso> <AAAA-MM-DD|nenhuma>"))?;
            let d = a.pos.get(2).map(String::as_str).filter(|d| *d != "nenhuma");
            b.definir_data_prova(c, d)?;
            println!("ok");
        }
        "taxonomia" => imprimir(&json!(b.arvore_taxon()?)),
        "provas" => imprimir(&json!(b.listar_provas(a.opts.get("concurso").map(String::as_str), None)?)),
        "desempenho" => {
            let u = usuario(&a)?;
            let c = concurso(&a, &b)?;
            imprimir(&b.exportar_desempenho(u, &c)?);
            eprintln!("(gravado em {})", dir.join("saida").join(format!("desempenho-{u}-{c}.json")).display());
        }
        "rating" => {
            let u = usuario(&a)?;
            let c = concurso(&a, &b)?;
            imprimir(&json!(b.rating(u, &c, None)?));
        }
        "revisao" => {
            let u = usuario(&a)?;
            let ag = b.agenda_revisao(u, None)?;
            let fila = summa_motor::fsrs::fila(&ag, summa_nucleo::analise::fim_do_dia(summa_nucleo::importar::agora()));
            imprimir(&json!({"vencidas": fila.len(), "fila": fila.iter().take(100).collect::<Vec<_>>()}));
        }
        "relatorio" => {
            let u = usuario(&a)?;
            let c = a.opts.get("concurso").map(String::as_str);
            let per = a.opts.get("periodo").map(String::as_str).unwrap_or("semana");
            let n = a.opts.get("n").and_then(|x| x.parse().ok()).unwrap_or(30);
            imprimir(&b.relatorio_periodo(u, c, per, n, a.opts.get("data").map(String::as_str))?);
        }
        "descobertas" => {
            let u = usuario(&a)?;
            imprimir(&b.descobertas(u, a.opts.get("concurso").map(String::as_str))?);
        }
        "bosque" => {
            let u = usuario(&a)?;
            imprimir(&b.bosque(u, a.opts.get("concurso").map(String::as_str), None, None)?);
        }
        "tutor" => {
            let u = usuario(&a)?;
            let c = concurso(&a, &b)?;
            let n = a.opts.get("n").and_then(|x| x.parse().ok()).unwrap_or(10);
            imprimir(&b.tutor(u, &c, n)?);
        }
        "importar" => {
            if a.pos.len() < 2 {
                bail!("uso: summa importar <arquivo.json|pasta>...");
            }
            let mut total = summa_nucleo::Relatorio::default();
            for p in &a.pos[1..] {
                let p = PathBuf::from(p);
                let arqs: Vec<PathBuf> = if p.is_dir() {
                    let mut v: Vec<_> = std::fs::read_dir(&p)?.flatten().map(|e| e.path()).filter(|x| x.extension().map_or(false, |e| e == "json")).collect();
                    v.sort();
                    v
                } else {
                    vec![p]
                };
                for f in arqs {
                    match b.importar_arquivo(&f) {
                        Ok(r) => {
                            eprintln!("{}: {}", f.display(), r.resumo());
                            total.somar(r);
                        }
                        Err(e) => {
                            eprintln!("{}: ERRO {e:#}", f.display());
                            total.erros.push(format!("{}: {e:#}", f.display()));
                        }
                    }
                }
            }
            imprimir(&json!(total));
        }
        "importar-entrada" => {
            let r = b.processar_entrada(&dir)?;
            imprimir(&json!(r.into_iter().map(|(n, x)| json!({"arquivo": n, "resultado": match x { Ok(r) => json!(r), Err(e) => json!({"erro": e}) }})).collect::<Vec<_>>()));
        }
        "importar-orbita" => {
            let d = a.pos.get(1).ok_or_else(|| anyhow!("uso: summa importar-orbita <caminho de site/dados>"))?;
            let t0 = std::time::Instant::now();
            let r = b.importar_orbita(&PathBuf::from(d), &dir)?;
            eprintln!("{} em {:.1} s", r.resumo(), t0.elapsed().as_secs_f64());
            let mut v = json!(r);
            if let Some(e) = v.get_mut("erros").and_then(|e| e.as_array_mut()) {
                e.truncate(40);
            }
            imprimir(&v);
        }
        "validar" => {
            let f = a.pos.get(1).ok_or_else(|| anyhow!("uso: summa validar <arquivo.json>"))?;
            // valida importando num banco em memória
            let mut tmp = Banco::em_memoria()?;
            for (_, spec) in b.listar_concursos()?.iter().map(|c| (c.id.clone(), b.spec_json(&c.id))) {
                if let Ok(s) = spec {
                    let _ = tmp.importar_spec(&s);
                }
            }
            let r = tmp.importar_arquivo(&PathBuf::from(f))?;
            imprimir(&json!(r));
            if !r.erros.is_empty() {
                std::process::exit(2);
            }
        }
        "prompt-estudo" => {
            let q = a.pos.get(1).ok_or_else(|| anyhow!("uso: summa prompt-estudo <questao> [--usuario N]"))?;
            let u = a.opts.get("usuario").and_then(|x| x.parse().ok());
            println!("{}", b.prompt_estudo_modo(q, u, summa_nucleo::prompts::ModoIa::de(a.opts.get("modo").map(String::as_str)))?);
        }
        "prompt-treinador" => {
            let u = usuario(&a)?;
            let c = concurso(&a, &b)?;
            println!("{}", b.prompt_treinador(u, &c, summa_nucleo::prompts::ModoIa::de(a.opts.get("modo").map(String::as_str)))?);
        }
        "prompt-correcao" => {
            let r: i64 = a.pos.get(1).ok_or_else(|| anyhow!("uso: summa prompt-correcao <resposta>"))?.parse()?;
            println!("{}", b.prompt_correcao(r)?);
        }
        "dificuldades" => {
            let c = concurso(&a, &b)?;
            let mut v = b.cobertura_dificuldade(&c)?;
            if let Some(u) = a.opts.get("usuario").and_then(|x| x.parse::<i64>().ok()) {
                let resps = b.respostas_usuario(u)?;
                let itens = b.itens()?;
                v["auditoria"] = summa_nucleo::analise::auditoria_dificuldade(&resps, &itens);
            }
            imprimir(&v);
        }
        "prompt-dificuldade" => {
            let c = concurso(&a, &b)?;
            let f = summa_nucleo::dificuldade::FiltroDificuldade {
                disciplina: a.opts.get("disciplina").cloned(),
                taxon: a.opts.get("taxon").cloned(),
                limite: a.opts.get("limite").and_then(|x| x.parse().ok()).unwrap_or(25),
                refazer: a.opts.contains_key("refazer"),
            };
            println!("{}", b.prompt_dificuldade(&c, &f)?);
        }
        "buscar" => {
            let f = summa_nucleo::Filtro {
                concurso: a.opts.get("concurso").cloned(),
                texto: a.opts.get("texto").cloned(),
                taxon: a.opts.get("taxon").cloned(),
                disciplina: a.opts.get("disciplina").cloned(),
                assunto: a.opts.get("assunto").cloned(),
                origem: a.opts.get("origem").cloned(),
                limite: a.opts.get("limite").and_then(|x| x.parse().ok()),
                ..Default::default()
            };
            imprimir(&b.buscar(&f)?);
        }
        "aulas" => {
            let f = summa_nucleo::FiltroAulas {
                questao: a.opts.get("questao").cloned(),
                concurso: a.opts.get("concurso").cloned(),
                taxon: a.opts.get("taxon").cloned(),
                assunto: a.opts.get("assunto").cloned(),
                texto: a.opts.get("texto").cloned(),
                estado: a.opts.get("estado").cloned(),
                usuario: a.opts.get("usuario").and_then(|x| x.parse().ok()),
            };
            imprimir(&json!(b.aulas(&f)?));
        }
        "prompt-aula" => {
            let f = a.pos.get(1).ok_or_else(|| anyhow!("uso: summa prompt-aula <arquivo.html> [--usuario N]"))?;
            // aceita "aulas/x.html" ou só "x.html"
            let nome = std::path::Path::new(f).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            let modo = summa_nucleo::prompts::ModoIa::de(a.opts.get("modo").map(String::as_str));
            println!("{}", b.prompt_continuar_aula_modo(&nome, a.opts.get("usuario").and_then(|x| x.parse().ok()), modo)?);
        }
        "reportes" => imprimir(&json!(b.listar_reportes(!a.opts.contains_key("todos"))?)),
        "questao" => imprimir(&b.questao_tela(a.pos.get(1).ok_or_else(|| anyhow!("uso: summa questao <id>"))?, true)?),
        "servir" => {
            drop(b);
            let porta: u16 = a.opts.get("porta").and_then(|x| x.parse().ok()).unwrap_or(8790);
            let ui = PathBuf::from(a.opts.get("ui").cloned().unwrap_or_else(|| "app/ui".into()));
            servir(&dir, &ui, porta)?;
        }
        "pacote-inicial" => {
            let sem = summa_nucleo::semente::semente_padrao().ok_or_else(|| anyhow!("o pacote inicial não está instalado (vem com o instalador do Summa)"))?;
            if a.opts.contains_key("trazer") {
                imprimir(&b.mesclar_semente(&sem)?);
            } else {
                let mut v = summa_nucleo::semente::resumo(&sem);
                v["pasta_do_pacote"] = json!(sem.to_string_lossy());
                v["faltando_aqui"] = b.semente_faltando(&sem)?;
                imprimir(&v);
            }
        }
        "gerar-semente" => {
            let destino = PathBuf::from(a.pos.get(1).ok_or_else(|| anyhow!("uso: summa gerar-semente <destino> [--pasta <pasta do atleta>]"))?);
            drop(b);
            imprimir(&summa_nucleo::semente::gerar(&dir, &destino)?);
        }
        "backup" => {
            drop(b);
            match pasta::backup_diario(&dir)? {
                Some(p) => println!("{}", p.display()),
                None => println!("já existe o backup de hoje"),
            }
        }
        outro => bail!("comando '{outro}' desconhecido. Veja: summa ajuda"),
    }
    Ok(())
}

/// Servidor HTTP mínimo (só 127.0.0.1): arquivos de `ui/` + POST /api {acao, args}.
/// Serve para testar as telas no navegador com o mesmo núcleo do app.
fn servir(dir: &std::path::Path, ui: &std::path::Path, porta: u16) -> Result<()> {
    use std::io::{BufRead, BufReader, Read, Write};
    std::env::set_var("SUMMA_PASTA", dir);
    let mut estado = summa_nucleo::api::Estado::iniciar();
    let l = std::net::TcpListener::bind(("127.0.0.1", porta))?;
    eprintln!("Summa em http://127.0.0.1:{porta}  (pasta {})", dir.display());
    for conn in l.incoming() {
        let Ok(mut c) = conn else { continue };
        let mut r = BufReader::new(c.try_clone()?);
        let mut linha = String::new();
        if r.read_line(&mut linha).is_err() {
            continue;
        }
        let partes: Vec<&str> = linha.split_whitespace().collect();
        if partes.len() < 2 {
            continue;
        }
        let (metodo, caminho) = (partes[0].to_string(), partes[1].split('?').next().unwrap_or("/").to_string());
        let mut tam = 0usize;
        let mut origem: Option<String> = None;
        loop {
            let mut h = String::new();
            if r.read_line(&mut h).is_err() || h.trim().is_empty() {
                break;
            }
            let hb = h.to_ascii_lowercase();
            if let Some(v) = hb.strip_prefix("content-length:") {
                tam = v.trim().parse().unwrap_or(0);
            } else if let Some(v) = hb.strip_prefix("origin:") {
                origem = Some(v.trim().to_string());
            }
        }
        let mut corpo = vec![0u8; tam];
        let _ = r.read_exact(&mut corpo);
        // a API só atende as próprias telas: uma aula aberta pelo navegador (origem "null",
        // ver /aulas/ abaixo) ou outro site não escreve no banco
        let origem_ok = origem.as_deref().map_or(true, |o| o == format!("http://127.0.0.1:{porta}") || o == format!("http://localhost:{porta}"));
        let (status, tipo, saida): (&str, &str, Vec<u8>) = if metodo == "POST" && caminho == "/api" && !origem_ok {
            ("403 Forbidden", "text/plain", b"origem recusada".to_vec())
        } else if metodo == "POST" && caminho == "/api" {
            let v: Value = serde_json::from_slice(&corpo).unwrap_or(Value::Null);
            let acao = v["acao"].as_str().unwrap_or("").to_string();
            let res = summa_nucleo::api::despachar(&mut estado, &acao, &v["args"]);
            let j = match res {
                Ok(x) => json!({"ok": x}),
                Err(e) => json!({"erro": format!("{e:#}")}),
            };
            ("200 OK", "application/json; charset=utf-8", j.to_string().into_bytes())
        } else if let Some(nome) = caminho.strip_prefix("/aulas/") {
            // aula da pasta do atleta (botão "Abrir" fora do app); só arquivos diretos de aulas/
            let nome = decodificar_url(nome);
            let p = dir.join("aulas").join(&nome);
            let ext_ok = p.extension().and_then(|x| x.to_str()).map_or(false, |x| x.eq_ignore_ascii_case("html") || x.eq_ignore_ascii_case("htm"));
            if nome.contains("..") || nome.contains('/') || nome.contains('\\') || !ext_ok || !p.is_file() {
                ("404 Not Found", "text/plain", b"nao encontrado".to_vec())
            } else {
                ("200 OK", "text/html; charset=utf-8", std::fs::read(&p).unwrap_or_default())
            }
        } else {
            let rel = if caminho == "/" { "index.html".to_string() } else { caminho.trim_start_matches('/').to_string() };
            let p = ui.join(&rel);
            if rel.contains("..") || !p.is_file() {
                ("404 Not Found", "text/plain", b"nao encontrado".to_vec())
            } else {
                let tipo = match p.extension().and_then(|x| x.to_str()).unwrap_or("") {
                    "html" => "text/html; charset=utf-8",
                    "css" => "text/css; charset=utf-8",
                    "js" => "text/javascript; charset=utf-8",
                    "svg" => "image/svg+xml",
                    "png" => "image/png",
                    "ico" => "image/x-icon",
                    _ => "application/octet-stream",
                };
                ("200 OK", tipo, std::fs::read(&p).unwrap_or_default())
            }
        };
        // a aula roda isolada (sandbox: origem opaca), sem acesso às telas nem à API
        let isola = if caminho.starts_with("/aulas/") { "Content-Security-Policy: sandbox allow-scripts allow-modals allow-forms allow-popups\r\n" } else { "" };
        let _ = write!(c, "HTTP/1.1 {status}\r\nContent-Type: {tipo}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{isola}Connection: close\r\n\r\n", saida.len());
        let _ = c.write_all(&saida);
    }
    Ok(())
}

/// `%20` e companhia de volta a texto (nomes de arquivo com espaço ou acento na URL).
fn decodificar_url(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(a), Some(z)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((a * 16 + z) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}
