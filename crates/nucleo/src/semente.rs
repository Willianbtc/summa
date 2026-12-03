//! PACOTE INICIAL (a "semente"): o Summa já vem com o banco de questões do projeto.
//!
//! Quem baixa o instalador não precisa importar nada: a pasta do atleta nova nasce com as
//! questões, as provas, os textos, a taxonomia, os concursos, as imagens que as questões usam e
//! as aulas prontas. A pessoa só cria o usuário dela.
//!
//! ```text
//! semente/                    (vai no instalador, ao lado do Summa.exe)
//!   summa.db                  só conteúdo: nenhuma linha de usuário, resposta, partida…
//!   aulas/*.html              aulas prontas
//!   midia/…                   só as imagens que alguma questão ou texto usa
//!   concursos/*.json          specs conferidas nos editais
//!   semente.json              o que tem dentro (para a tela "Pacote do Summa")
//! ```
//!
//! Três operações:
//! - `gerar`: monta a semente a partir de uma pasta do atleta (na hora de publicar a versão).
//!   O banco copiado é esvaziado de TUDO o que não está na lista `CONTEUDO` (lista branca: uma
//!   tabela pessoal criada no futuro já nasce fora da semente).
//! - `plantar`: pasta nova (sem `summa.db`) recebe a semente inteira. Chamada por `Banco::abrir`.
//! - `Banco::mesclar_semente`: quem já tem banco traz só o que falta (pelo id; nada do que já
//!   existe é tocado: questão nunca muda de id, e as respostas apontam para ela).

use crate::banco::Banco;
use crate::esquema;
use anyhow::{bail, Context, Result};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Tabelas de conteúdo, as únicas que a semente leva. Ordem: pais antes dos filhos.
pub const CONTEUDO: &[&str] = &["taxon", "textos", "concursos", "questoes", "provas", "prova_itens", "dificuldades"];

/// Subpastas de arquivos que a semente leva (só arquivos que faltam são copiados).
const PASTAS: &[&str] = &["aulas", "midia", "concursos"];

/// Onde está a semente instalada: `SUMMA_SEMENTE`, ou `semente/` ao lado do programa, ou na
/// pasta de instalação padrão (`%LOCALAPPDATA%\Summa\semente`, para o `summa.exe` copiado na
/// pasta do atleta). Só vale se tiver o `summa.db`.
pub fn semente_padrao() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("SUMMA_SEMENTE").map(PathBuf::from) {
        return p.join("summa.db").exists().then_some(p);
    }
    if cfg!(test) {
        return None; // os testes nunca plantam o banco instalado nesta máquina
    }
    let ao_lado = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("semente")));
    let instalada = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Summa").join("semente"));
    [ao_lado, instalada].into_iter().flatten().find(|p| p.join("summa.db").exists())
}

/// Caminhos `midia/…` citados no texto (`[[img:midia/x.png]]`, `src="midia/x.png"`…).
fn caminhos_de_midia(t: &str, saida: &mut BTreeSet<String>) {
    let mut resto = t;
    while let Some(i) = resto.find("midia/") {
        let cauda = &resto[i..];
        let fim = cauda.find(|ch: char| ch.is_whitespace() || "]|)\"'<>,;".contains(ch)).unwrap_or(cauda.len());
        let c = cauda[..fim].trim_end_matches(['.', ':']);
        if c.len() > "midia/".len() && !c.contains("..") && c.contains('.') {
            saida.insert(c.to_string());
        }
        resto = &cauda[fim.max(1)..];
    }
}

fn imagens_usadas(c: &Connection) -> Result<BTreeSet<String>> {
    let mut v = BTreeSet::new();
    let mut st = c.prepare(
        "SELECT coalesce(enunciado,'') || ' ' || coalesce(alternativas,'') || ' ' || coalesce(comentario,'') || ' ' || coalesce(extra,'') FROM questoes
         UNION ALL SELECT conteudo FROM textos",
    )?;
    let linhas = st.query_map([], |r| r.get::<_, String>(0))?;
    for t in linhas {
        caminhos_de_midia(&t?, &mut v);
    }
    Ok(v)
}

/// Copia `origem/rel` para `destino/rel` se ainda não existir lá. Devolve se copiou.
fn copiar_se_falta(origem: &Path, destino: &Path, rel: &str) -> Result<bool> {
    let de = origem.join(rel);
    let para = destino.join(rel);
    if para.exists() || !de.is_file() {
        return Ok(false);
    }
    if let Some(d) = para.parent() {
        fs::create_dir_all(d)?;
    }
    fs::copy(&de, &para).with_context(|| format!("não consegui copiar {}", de.display()))?;
    Ok(true)
}

/// Todos os arquivos de uma subpasta, como caminhos relativos com `/`.
fn arquivos(base: &Path, sub: &str) -> Vec<String> {
    fn andar(dir: &Path, base: &Path, v: &mut Vec<String>) {
        let Ok(ls) = fs::read_dir(dir) else { return };
        for e in ls.flatten() {
            let p = e.path();
            if p.is_dir() {
                andar(&p, base, v);
            } else if let Ok(r) = p.strip_prefix(base) {
                v.push(r.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut v = vec![];
    andar(&base.join(sub), base, &mut v);
    v.sort();
    v
}

/// Copia da semente as aulas, imagens e specs que faltam na pasta. Devolve quantos de cada.
fn copiar_arquivos(semente: &Path, pasta: &Path) -> Result<Value> {
    let mut out = json!({});
    for sub in PASTAS {
        let mut n = 0;
        for rel in arquivos(semente, sub) {
            if copiar_se_falta(semente, pasta, &rel)? {
                n += 1;
            }
        }
        out[*sub] = json!(n);
    }
    Ok(out)
}

fn contar(c: &Connection, tabela: &str) -> Result<i64> {
    Ok(c.query_row(&format!("SELECT COUNT(*) FROM \"{tabela}\""), [], |r| r.get(0))?)
}

/// Monta a semente em `destino` a partir da pasta do atleta `origem`. Apaga antes, em
/// `destino`, só o que ela mesma escreve (o banco, `semente.json` e as três subpastas).
pub fn gerar(origem: &Path, destino: &Path) -> Result<Value> {
    let db = origem.join("summa.db");
    if !db.exists() {
        bail!("não há summa.db em {}", origem.display());
    }
    let (o, d) = (origem.canonicalize()?, destino.canonicalize().unwrap_or_else(|_| destino.to_path_buf()));
    if o == d || o.starts_with(&d) {
        bail!("a semente não pode ser gerada na própria pasta do atleta nem numa pasta acima dela");
    }
    fs::create_dir_all(destino)?;
    for f in ["summa.db", "summa.db-wal", "summa.db-shm", "semente.json"] {
        let _ = fs::remove_file(destino.join(f));
    }
    for s in PASTAS {
        let _ = fs::remove_dir_all(destino.join(s));
    }
    let novo = destino.join("summa.db");
    {
        let c = Connection::open(&db)?;
        esquema::conferir_versao(&c)?;
        // VACUUM INTO: cópia consistente mesmo com o app aberto
        c.execute("VACUUM INTO ?1", [novo.to_string_lossy().to_string()])?;
    }
    let c = Connection::open(&novo)?;
    esquema::migrar(&c)?;
    let tabelas: Vec<String> = c
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for t in &tabelas {
        if !CONTEUDO.contains(&t.as_str()) {
            c.execute(&format!("DELETE FROM \"{t}\""), [])?;
        }
    }
    c.pragma_update(None, "journal_mode", "DELETE")?;
    c.execute_batch("VACUUM;")?;

    let imgs = imagens_usadas(&c)?;
    let mut copiadas = 0;
    for rel in &imgs {
        if copiar_se_falta(origem, destino, rel)? {
            copiadas += 1;
        }
    }
    let mut aulas = 0;
    let mut specs = 0;
    for (sub, ext, n) in [("aulas", "html", &mut aulas), ("concursos", "json", &mut specs)] {
        for rel in arquivos(origem, sub) {
            // só o nível de cima (a IA às vezes guarda rascunhos em subpastas)
            if rel.matches('/').count() == 1 && rel.ends_with(&format!(".{ext}")) && copiar_se_falta(origem, destino, &rel)? {
                *n += 1;
            }
        }
    }
    let resumo = json!({
        "summa_semente": 1,
        "programa": env!("CARGO_PKG_VERSION"),
        "esquema": esquema::versao_conhecida(),
        "gerada": chrono::Local::now().format("%Y-%m-%d").to_string(),
        "questoes": contar(&c, "questoes")?,
        "provas": contar(&c, "provas")?,
        "concursos": contar(&c, "concursos")?,
        "textos": contar(&c, "textos")?,
        "aulas": aulas,
        "specs": specs,
        "imagens": copiadas,
        "imagens_citadas_sem_arquivo": imgs.len() - copiadas,
    });
    drop(c);
    fs::write(destino.join("semente.json"), serde_json::to_string_pretty(&resumo)?)?;
    Ok(resumo)
}

/// Pasta sem banco recebe a semente inteira. Devolve se plantou. Não faz nada se já houver
/// banco (ou restos dele: um `-wal` solto seria aplicado no banco errado).
pub fn plantar(semente: &Path, pasta: &Path) -> Result<bool> {
    let db = pasta.join("summa.db");
    let origem = semente.join("summa.db");
    if db.exists() || pasta.join("summa.db-wal").exists() || !origem.exists() {
        return Ok(false);
    }
    fs::create_dir_all(pasta)?;
    // copia com outro nome e renomeia: banco pela metade nunca fica com o nome certo
    let tmp = pasta.join("summa.db.semente");
    fs::copy(&origem, &tmp).with_context(|| format!("não consegui copiar o pacote inicial para {}", pasta.display()))?;
    fs::rename(&tmp, &db)?;
    copiar_arquivos(semente, pasta)?;
    Ok(true)
}

/// O que a semente diz ter (o `semente.json`).
pub fn resumo(semente: &Path) -> Value {
    fs::read_to_string(semente.join("semente.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}))
}

impl Banco {
    /// Colunas que as duas tabelas têm (a semente pode ser de um esquema um pouco diferente).
    fn colunas_comuns(&self, tabela: &str) -> Result<Vec<String>> {
        let ler = |esq: &str| -> Result<Vec<String>> {
            let mut st = self.c.prepare(&format!("PRAGMA {esq}.table_info(\"{tabela}\")"))?;
            let v = st.query_map([], |r| r.get::<_, String>(1))?.collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(v)
        };
        let fora = ler("semente")?;
        Ok(ler("main")?.into_iter().filter(|c| fora.contains(c)).collect())
    }

    /// Quanto da semente ainda falta neste banco (para a tela oferecer "trazer").
    pub fn semente_faltando(&self, semente: &Path) -> Result<Value> {
        let db = semente.join("summa.db");
        self.c.execute("ATTACH DATABASE ?1 AS semente", [db.to_string_lossy().to_string()])?;
        let r = (|| -> Result<Value> {
            let mut v = json!({});
            for (t, chave) in [("questoes", "m.id = s.id"), ("provas", "m.id = s.id"), ("concursos", "m.id = s.id"), ("dificuldades", "m.questao = s.questao AND m.autor = s.autor")] {
                // semente de um esquema anterior pode não ter a tabela
                if self.colunas_comuns(t)?.is_empty() {
                    v[t] = json!(0);
                    continue;
                }
                let n: i64 = self.c.query_row(
                    &format!("SELECT COUNT(*) FROM semente.{t} s WHERE NOT EXISTS (SELECT 1 FROM main.{t} m WHERE {chave})"),
                    [],
                    |r| r.get(0),
                )?;
                v[t] = json!(n);
            }
            Ok(v)
        })();
        self.c.execute("DETACH DATABASE semente", [])?;
        let mut v = r?;
        let aulas = arquivos(semente, "aulas").into_iter().filter(|a| !self.pasta.join(a).exists()).count();
        v["aulas"] = json!(aulas);
        Ok(v)
    }

    /// Traz da semente o que falta neste banco: taxonomia, textos, concursos, questões e provas
    /// novos (pelo id, `INSERT OR IGNORE`: o que já existe fica como está), mais as aulas, as
    /// imagens e as specs que faltam na pasta. Não toca em nada do usuário.
    pub fn mesclar_semente(&mut self, semente: &Path) -> Result<Value> {
        let db = semente.join("summa.db");
        if !db.exists() {
            bail!("o pacote inicial não está instalado ({})", semente.display());
        }
        self.c.execute("ATTACH DATABASE ?1 AS semente", [db.to_string_lossy().to_string()])?;
        let r = (|| -> Result<Value> {
            let tx = self.c.unchecked_transaction()?;
            let mut v = json!({});
            for t in CONTEUDO {
                let cols = self.colunas_comuns(t)?;
                if cols.is_empty() {
                    continue;
                }
                let lista = cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
                let n = tx.execute(&format!("INSERT OR IGNORE INTO main.\"{t}\" ({lista}) SELECT {lista} FROM semente.\"{t}\""), [])?;
                v[*t] = json!(n);
            }
            tx.commit()?;
            Ok(v)
        })();
        self.c.execute("DETACH DATABASE semente", [])?;
        let mut v = r?;
        v["arquivos"] = copiar_arquivos(semente, &self.pasta)?;
        self.limpar_cache();
        Ok(v)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    fn temp(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("summa-semente-{nome}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    fn com_conteudo(b: &mut Banco, ids: &[&str]) {
        let spec = json!({"id": "tst", "nome": "Teste", "banca": "X", "duracao_min": 60,
            "pontuacao": {"certa": 1, "errada": 0, "branco": 0},
            "classificacao": {"corte": 0.6, "primeiro": 0.9},
            "disciplinas": [{"id": "mat", "nome": "Matemática", "questoes": 2, "assuntos": [{"id": "porc", "nome": "Porcentagem", "questoes": 2}]}]});
        b.importar_valor(&spec, "spec", &Default::default(), &Default::default()).unwrap();
        let qs: Vec<Value> = ids
            .iter()
            .enumerate()
            .map(|(i, id)| {
                json!({"id": id, "numero": i + 1, "disciplina": "mat", "assunto": "porc",
                       "enunciado": format!("Quanto é 10% de 50?
[[img:midia/tst/{id}.png]]"),
                       "alternativas": {"A": "5", "B": "10", "C": "15", "D": "20", "E": "25"}, "correta": "A", "fonte": "ia"})
            })
            .collect();
        b.importar_valor(&json!({"id": "tst-p1", "concurso": "tst", "tipo": "prova", "titulo": "Prova 1", "duracao_min": 60, "questoes": qs}), "x", &Default::default(), &Default::default())
            .unwrap();
    }

    #[test]
    fn caminhos_de_midia_achados_no_texto() {
        let mut v = BTreeSet::new();
        caminhos_de_midia("Veja [[img:midia/a/b.png]] e <img src=\"midia/c.jpg\">. Fim midia/ sozinho.", &mut v);
        assert_eq!(v.into_iter().collect::<Vec<_>>(), vec!["midia/a/b.png", "midia/c.jpg"]);
    }

    #[test]
    fn semente_leva_conteudo_e_nenhum_dado_pessoal_e_planta_e_mescla() {
        let origem = temp("origem");
        let destino = temp("destino");
        let mut b = Banco::abrir(&origem).unwrap();
        com_conteudo(&mut b, &["q1", "q2"]);
        fs::create_dir_all(origem.join("midia/tst")).unwrap();
        fs::write(origem.join("midia/tst/q1.png"), b"png").unwrap();
        fs::write(origem.join("midia/tst/sobra.png"), b"png").unwrap(); // ninguém usa: fica fora
        fs::write(origem.join("aulas/2026-12-01-porcentagem.html"), "<html>aula</html>").unwrap();
        // dados pessoais
        let u = b.criar_usuario("Fulano de Tal", None).unwrap();
        let s = b.iniciar_sessao(u, &crate::OpcoesSessao { modo: "treino".into(), concurso: Some("tst".into()), ..Default::default() }).unwrap();
        let sid = s["id"].as_i64().unwrap();
        let q = s["itens"][0]["id"].as_str().unwrap().to_string();
        b.responder(sid, &q, Some("A"), Some(2), Some(5000)).unwrap();
        b.c.execute("INSERT INTO reportes (usuario, questao, motivo, texto, t) VALUES (?1, 'q1', 'gabarito', 'Fulano acha que é B', 1)", [u]).unwrap();
        drop(b);

        let r = gerar(&origem, &destino).unwrap();
        assert_eq!(r["questoes"], 2);
        assert_eq!(r["aulas"], 1);
        assert_eq!(r["imagens"], 1);
        assert!(destino.join("midia/tst/q1.png").exists());
        assert!(!destino.join("midia/tst/sobra.png").exists());
        let c = Connection::open(destino.join("summa.db")).unwrap();
        let tabelas: Vec<String> = c
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        for t in &tabelas {
            if !CONTEUDO.contains(&t.as_str()) {
                assert_eq!(contar(&c, t).unwrap(), 0, "a tabela {t} foi para a semente com dados");
            }
        }
        let bruto = fs::read(destino.join("summa.db")).unwrap();
        assert!(!String::from_utf8_lossy(&bruto).contains("Fulano"), "nome do usuário dentro do arquivo da semente");
        drop(c);

        // pasta nova: nasce com tudo
        let nova = temp("nova");
        assert!(plantar(&destino, &nova).unwrap());
        assert!(!plantar(&destino, &nova).unwrap(), "plantar de novo não pode pisar no banco");
        let b2 = Banco::abrir(&nova).unwrap();
        assert_eq!(contar(&b2.c, "questoes").unwrap(), 2);
        assert_eq!(contar(&b2.c, "usuarios").unwrap(), 0);
        assert!(nova.join("aulas/2026-12-01-porcentagem.html").exists());
        assert!(nova.join("midia/tst/q1.png").exists());
        drop(b2);

        // banco que já existe: traz só o que falta e não mexe no que é dele
        let velha = temp("velha");
        let mut b3 = Banco::abrir(&velha).unwrap();
        com_conteudo(&mut b3, &["q1"]);
        b3.c.execute("UPDATE questoes SET comentario = 'meu comentário' WHERE id = 'q1'", []).unwrap();
        let u3 = b3.criar_usuario("Ciclano", None).unwrap();
        let falta = b3.semente_faltando(&destino).unwrap();
        assert_eq!(falta["questoes"], 1);
        assert_eq!(falta["aulas"], 1);
        let m = b3.mesclar_semente(&destino).unwrap();
        assert_eq!(m["questoes"], 1);
        assert_eq!(m["prova_itens"], 1);
        assert_eq!(contar(&b3.c, "questoes").unwrap(), 2);
        let com: String = b3.c.query_row("SELECT comentario FROM questoes WHERE id = 'q1'", [], |r| r.get(0)).unwrap();
        assert_eq!(com, "meu comentário");
        assert_eq!(b3.usuario(u3).unwrap().nome, "Ciclano");
        assert_eq!(b3.semente_faltando(&destino).unwrap()["questoes"], 0);
        assert!(velha.join("aulas/2026-12-01-porcentagem.html").exists());
        drop(b3);

        for d in [origem, destino, nova, velha] {
            let _ = fs::remove_dir_all(d);
        }
    }
}
