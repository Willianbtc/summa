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
//! - `Banco::aplicar_correcoes` (D-061): texto que o projeto corrigiu depois (destaque que
//!   faltava, hífen de quebra de linha, texto de apoio religado) chega a quem já tem o banco.
//!   `gerar` compara a semente nova com a anterior e grava em `correcoes.json`, para cada questão
//!   ou texto que mudou, as assinaturas das versões antigas. Na pasta do atleta só é reescrito o
//!   que ainda está igual a uma delas: o que o atleta ou a IA dele editou fica como está. Muda o
//!   texto (enunciado, alternativas, comentário, texto de apoio), nunca o id nem o gabarito.

use crate::banco::Banco;
use crate::esquema;
use anyhow::{bail, Context, Result};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Tabelas de conteúdo, as únicas que a semente leva. Ordem: pais antes dos filhos.
pub const CONTEUDO: &[&str] = &["taxon", "textos", "concursos", "questoes", "provas", "prova_itens", "dificuldades"];

/// Subpastas de arquivos que a semente leva (só arquivos que faltam são copiados).
const PASTAS: &[&str] = &["aulas", "midia", "concursos"];

/// Arquivo da semente com as assinaturas das versões antigas do que foi corrigido (D-061).
const CORRECOES: &str = "correcoes.json";
/// Chave da tabela `meta` com o hash do `correcoes.json` já aplicado nesta pasta.
const META_CORRECOES: &str = "correcoes_semente";
/// O que a correção compara e reescreve. Nunca `id` nem `correta`: as respostas apontam para o
/// id, e gabarito trocado mudaria o acerto de respostas já dadas.
const COLS_QUESTAO: &[&str] = &["enunciado", "alternativas", "comentario", "texto_id"];
const COLS_TEXTO: &[&str] = &["titulo", "conteudo", "fonte"];

/// `"questoes"`/`"textos"` → id → assinaturas das versões antigas.
type Correcoes = BTreeMap<String, BTreeMap<String, Vec<String>>>;

fn hex(b: &[u8], n: usize) -> String {
    b.iter().take(n).map(|x| format!("{x:02x}")).collect()
}

fn assinatura(partes: &[Option<String>]) -> String {
    let mut h = Sha256::new();
    for p in partes {
        h.update(p.as_deref().unwrap_or("").as_bytes());
        h.update([0x1f]);
    }
    hex(&h.finalize(), 12)
}

/// id → assinatura das colunas `cols` de cada linha de `esq.tabela`.
fn assinaturas(c: &Connection, esq: &str, tabela: &str, cols: &[&str]) -> Result<BTreeMap<String, String>> {
    let lista = cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
    let mut st = c.prepare(&format!("SELECT id, {lista} FROM {esq}.\"{tabela}\""))?;
    let mut linhas = st.query([])?;
    let mut v = BTreeMap::new();
    while let Some(r) = linhas.next()? {
        let id: String = r.get(0)?;
        let partes = (1..=cols.len()).map(|i| r.get::<_, Option<String>>(i)).collect::<rusqlite::Result<Vec<_>>>()?;
        v.insert(id, assinatura(&partes));
    }
    Ok(v)
}

fn tabelas_assinadas() -> [(&'static str, &'static [&'static str]); 2] {
    [("questoes", COLS_QUESTAO), ("textos", COLS_TEXTO)]
}

/// Assinaturas do conteúdo de uma semente já gerada (vazio se não houver ou não abrir).
fn assinaturas_da_semente(db: &Path) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut v = BTreeMap::new();
    let Ok(c) = Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) else { return v };
    for (t, cols) in tabelas_assinadas() {
        if let Ok(a) = assinaturas(&c, "main", t, cols) {
            v.insert(t.to_string(), a);
        }
    }
    v
}

fn ler_correcoes(semente: &Path) -> Correcoes {
    fs::read_to_string(semente.join(CORRECOES)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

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
    // D-061: antes de apagar a semente anterior, guarda o que ela tinha (para as correções)
    let anteriores = if destino.join("summa.db").exists() { assinaturas_da_semente(&destino.join("summa.db")) } else { BTreeMap::new() };
    let mut correcoes = ler_correcoes(destino);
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

    // o que mudou desde a semente anterior: a assinatura antiga entra na lista daquele id (as
    // listas se acumulam de versão em versão: quem pulou versões também recebe a correção)
    for (t, cols) in tabelas_assinadas() {
        let novas = assinaturas(&c, "main", t, cols)?;
        let lista = correcoes.entry(t.to_string()).or_default();
        if let Some(velhas) = anteriores.get(t) {
            for (id, a) in velhas {
                if novas.get(id).is_some_and(|n| n != a) {
                    let l = lista.entry(id.clone()).or_default();
                    if !l.contains(a) {
                        l.push(a.clone());
                    }
                }
            }
        }
        // conteúdo que voltou a uma versão antiga: a atual nunca é "antiga"
        for (id, l) in lista.iter_mut() {
            if let Some(n) = novas.get(id) {
                l.retain(|x| x != n);
            }
        }
        lista.retain(|_, l| !l.is_empty());
    }
    fs::write(destino.join(CORRECOES), serde_json::to_string_pretty(&correcoes)?)?;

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
        "correcoes": {
            "questoes": correcoes.get("questoes").map_or(0, |m| m.len()),
            "textos": correcoes.get("textos").map_or(0, |m| m.len()),
        },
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
        v["corrigidas"] = self.aplicar_correcoes(semente)?;
        self.limpar_cache();
        Ok(v)
    }

    /// Correções de texto da semente (D-061; ver o topo deste arquivo). Reescreve só questão ou
    /// texto que está igual a uma versão antiga da semente; o que alguém editou aqui fica. Roda
    /// uma vez por `correcoes.json` (o hash dele fica na tabela `meta`). `Banco::abrir` chama.
    pub fn aplicar_correcoes(&mut self, semente: &Path) -> Result<Value> {
        let db = semente.join("summa.db");
        let Ok(bruto) = fs::read(semente.join(CORRECOES)) else { return Ok(json!({"questoes": 0, "textos": 0})) };
        if !db.exists() {
            return Ok(json!({"questoes": 0, "textos": 0}));
        }
        let h = hex(&Sha256::digest(&bruto), 12);
        let feito: Option<String> = self.c.query_row("SELECT valor FROM meta WHERE chave = ?1", [META_CORRECOES], |r| r.get(0)).optional()?;
        if feito.as_deref() == Some(h.as_str()) {
            return Ok(json!({"questoes": 0, "textos": 0}));
        }
        let corr: Correcoes = serde_json::from_slice(&bruto).context("o correcoes.json do pacote inicial está ilegível")?;
        self.c.execute("ATTACH DATABASE ?1 AS semente", [db.to_string_lossy().to_string()])?;
        let r = (|| -> Result<Value> {
            let tx = self.c.unchecked_transaction()?;
            let mut v = json!({});
            for (t, cols) in tabelas_assinadas() {
                let mut n = 0;
                let lista = corr.get(t).filter(|m| !m.is_empty());
                if let Some(lista) = lista {
                    let locais = assinaturas(&tx, "main", t, cols)?;
                    let mut set: Vec<&str> = cols.to_vec();
                    if t == "questoes" {
                        set.push("hash"); // o hash de duplicata acompanha o texto
                    }
                    let set = set.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
                    let sql = format!(
                        "UPDATE main.\"{t}\" SET ({set}) = (SELECT {set} FROM semente.\"{t}\" s WHERE s.id = ?1)
                         WHERE id = ?1 AND EXISTS (SELECT 1 FROM semente.\"{t}\" s WHERE s.id = ?1)"
                    );
                    for (id, antigas) in lista {
                        if locais.get(id).is_some_and(|a| antigas.contains(a)) {
                            n += tx.execute(&sql, [id])?;
                        }
                    }
                }
                v[t] = json!(n);
            }
            // texto de apoio novo que uma questão corrigida passou a citar
            let cols = self.colunas_comuns("textos")?;
            if !cols.is_empty() {
                let lista = cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
                let n = tx.execute(
                    &format!("INSERT OR IGNORE INTO main.textos ({lista}) SELECT {lista} FROM semente.textos WHERE id IN (SELECT texto_id FROM main.questoes WHERE texto_id IS NOT NULL)"),
                    [],
                )?;
                v["textos_novos"] = json!(n);
            }
            tx.execute("INSERT OR REPLACE INTO meta (chave, valor) VALUES (?1, ?2)", [META_CORRECOES, h.as_str()])?;
            tx.commit()?;
            Ok(v)
        })();
        self.c.execute("DETACH DATABASE semente", [])?;
        self.limpar_cache();
        r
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

    fn campo(b: &Banco, sql: &str) -> Option<String> {
        b.c.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn correcao_da_semente_chega_a_quem_ja_tem_e_poupa_o_que_foi_editado() {
        let origem = temp("corr-origem");
        let destino = temp("corr-destino");
        let mut b = Banco::abrir(&origem).unwrap();
        com_conteudo(&mut b, &["q1", "q2", "q3"]);
        drop(b);
        let r = gerar(&origem, &destino).unwrap();
        assert_eq!(r["correcoes"]["questoes"], 0, "a primeira semente não tem o que corrigir");

        // dois atletas com a semente antiga; um deles anota a q2 (edição dele)
        let (atleta, pulou) = (temp("corr-atleta"), temp("corr-pulou"));
        assert!(plantar(&destino, &atleta).unwrap());
        assert!(plantar(&destino, &pulou).unwrap());
        let a = Banco::abrir(&atleta).unwrap();
        a.c.execute("UPDATE questoes SET comentario = 'minha anotação' WHERE id = 'q2'", []).unwrap();
        drop(a);

        // o projeto corrige o destaque da q1 e da q2, liga a q3 a um texto novo e troca o
        // gabarito da q1 (este nunca vem pela correção)
        let b = Banco::abrir(&origem).unwrap();
        b.c.execute("UPDATE questoes SET enunciado = 'Quanto é **10%** de 50?', hash = 'novo' WHERE id IN ('q1', 'q2')", []).unwrap();
        b.c.execute("INSERT INTO textos (id, titulo, conteudo, fonte) VALUES ('tst-p1:t1', 'Texto', 'Era uma vez.', 'prova')", []).unwrap();
        b.c.execute("UPDATE questoes SET texto_id = 'tst-p1:t1' WHERE id = 'q3'", []).unwrap();
        b.c.execute("UPDATE questoes SET correta = 'B' WHERE id = 'q1'", []).unwrap();
        drop(b);
        let r = gerar(&origem, &destino).unwrap();
        assert_eq!(r["correcoes"]["questoes"], 3);

        let mut a = Banco::abrir(&atleta).unwrap(); // nos testes o Banco::abrir não acha semente
        let v = a.aplicar_correcoes(&destino).unwrap();
        assert_eq!(v["questoes"], 2, "q1 e q3 corrigidas; a q2 foi editada aqui: {v}");
        assert_eq!(v["textos_novos"], 1);
        assert_eq!(campo(&a, "SELECT enunciado FROM questoes WHERE id = 'q1'").unwrap(), "Quanto é **10%** de 50?");
        assert_eq!(campo(&a, "SELECT hash FROM questoes WHERE id = 'q1'").unwrap(), "novo");
        assert_eq!(campo(&a, "SELECT correta FROM questoes WHERE id = 'q1'").unwrap(), "A", "gabarito não muda pela correção");
        assert!(campo(&a, "SELECT enunciado FROM questoes WHERE id = 'q2'").unwrap().starts_with("Quanto é 10%"), "edição do atleta preservada");
        assert_eq!(campo(&a, "SELECT comentario FROM questoes WHERE id = 'q2'").unwrap(), "minha anotação");
        assert_eq!(campo(&a, "SELECT texto_id FROM questoes WHERE id = 'q3'").unwrap(), "tst-p1:t1");
        assert_eq!(campo(&a, "SELECT conteudo FROM textos WHERE id = 'tst-p1:t1'").unwrap(), "Era uma vez.");
        assert_eq!(a.aplicar_correcoes(&destino).unwrap()["questoes"], 0, "o mesmo correcoes.json não roda duas vezes");
        drop(a);

        // a semente seguinte corrige o comentário da q1 e guarda as duas versões antigas:
        // quem pulou a versão anterior recebe as duas correções de uma vez
        let b = Banco::abrir(&origem).unwrap();
        b.c.execute("UPDATE questoes SET comentario = 'Comentário revisto.' WHERE id = 'q1'", []).unwrap();
        b.c.execute("UPDATE textos SET conteudo = 'Era uma vez um texto.' WHERE id = 'tst-p1:t1'", []).unwrap();
        drop(b);
        gerar(&origem, &destino).unwrap();
        let corr = ler_correcoes(&destino);
        assert_eq!(corr["questoes"]["q1"].len(), 2);
        assert_eq!(corr["questoes"]["q3"].len(), 1);
        assert_eq!(corr["textos"]["tst-p1:t1"].len(), 1);
        for pasta in [&atleta, &pulou] {
            let mut p = Banco::abrir(pasta).unwrap();
            p.aplicar_correcoes(&destino).unwrap();
            assert_eq!(campo(&p, "SELECT enunciado FROM questoes WHERE id = 'q1'").unwrap(), "Quanto é **10%** de 50?");
            assert_eq!(campo(&p, "SELECT comentario FROM questoes WHERE id = 'q1'").unwrap(), "Comentário revisto.");
            assert_eq!(campo(&p, "SELECT conteudo FROM textos WHERE id = 'tst-p1:t1'").unwrap(), "Era uma vez um texto.");
            assert_eq!(campo(&p, "SELECT correta FROM questoes WHERE id = 'q1'").unwrap(), "A");
        }
        let p = Banco::abrir(&pulou).unwrap();
        assert_eq!(campo(&p, "SELECT enunciado FROM questoes WHERE id = 'q2'").unwrap(), "Quanto é **10%** de 50?", "sem edição, a q2 também é corrigida");
        drop(p);

        for d in [origem, destino, atleta, pulou] {
            let _ = fs::remove_dir_all(d);
        }
    }
}
