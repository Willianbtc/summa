//! BIBLIOTECA DE AULAS: as aulas HTML que a IA do estudante cria em `aulas/`.
//!
//! A aula carrega os próprios metadados num bloco no `<head>`:
//!
//! ```html
//! <script type="application/json" id="summa-aula">
//! {"versao": 1, "questoes": ["tp26-prova-2018-q55"], "taxons": ["mat.financeira.desconto"],
//!  "concurso": "tp26-adm", "titulo": "...", "resumo": "...", "estado": "concluida",
//!  "criada": "2026-11-29", "continuacao": "onde parou / o que falta"}
//! </script>
//! ```
//!
//! A IA só escreve o arquivo (nunca o banco). O Summa lê o bloco e guarda um cache na tabela
//! `aulas` (relido quando o arquivo muda). Com o id da questão, o Summa deduz pelo banco o
//! assunto, o nó da taxonomia e o concurso que faltarem. Aula sem bloco continua aparecendo,
//! como "sem vínculo".
//!
//! A aula revela o gabarito: as telas só a oferecem depois de o atleta responder (ver
//! `app/ui/js/telas/sessao.js`) e avisam quando ela cobre questão ainda não respondida.

use crate::banco::Banco;
use crate::importar::agora;
use anyhow::{anyhow, Result};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// Filtros da biblioteca (todos opcionais; combinam com "e").
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FiltroAulas {
    pub concurso: Option<String>,
    /// nó da taxonomia; pega também os nós de baixo (`mat` acha `mat.financeira.desconto`)
    pub taxon: Option<String>,
    /// assunto da spec (de alguma questão ligada à aula)
    pub assunto: Option<String>,
    pub questao: Option<String>,
    pub texto: Option<String>,
    /// `concluida` · `em-andamento` · `sem-vinculo`
    pub estado: Option<String>,
    /// para marcar quais questões ligadas o atleta ainda não respondeu
    pub usuario: Option<i64>,
}

/// Lê o bloco `<script ... id="summa-aula">{json}</script>`.
/// `Ok(None)`: a aula não tem bloco. `Err`: tem, mas o JSON é inválido (o motivo vai para a tela).
pub fn ler_metadados(html: &str) -> Result<Option<Value>, String> {
    let baixo = html.to_ascii_lowercase(); // mesmos índices de byte que `html`
    let mut de = 0;
    while let Some(k) = baixo[de..].find("<script") {
        let ini = de + k;
        let Some(fim_tag) = baixo[ini..].find('>').map(|x| ini + x) else { break };
        let tag = &baixo[ini..fim_tag];
        de = fim_tag + 1;
        let tem_id = ["id=\"summa-aula\"", "id='summa-aula'", "id=summa-aula"].iter().any(|p| tag.contains(p));
        if !tem_id {
            continue;
        }
        let Some(fim) = baixo[de..].find("</script").map(|x| de + x) else {
            return Err("bloco summa-aula sem </script>".into());
        };
        let v: Value = serde_json::from_str(html[de..fim].trim()).map_err(|e| format!("JSON do bloco summa-aula inválido: {e}"))?;
        if !v.is_object() {
            return Err("o bloco summa-aula precisa ser um objeto JSON {…}".into());
        }
        return Ok(Some(v));
    }
    Ok(None)
}

/// Conteúdo de `<title>` (fallback do título quando não há metadados).
pub fn ler_titulo(html: &str) -> Option<String> {
    let baixo = html.to_ascii_lowercase();
    let i = baixo.find("<title")?;
    let i = i + baixo[i..].find('>')? + 1;
    let f = i + baixo[i..].find("</title")?;
    let t = html[i..f].trim().replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'");
    (!t.is_empty()).then_some(t)
}

/// Lista de textos de um campo que pode vir como lista ou como texto único.
fn lista(m: &Value, plural: &str, singular: &str) -> Vec<String> {
    let mut v: Vec<String> = match &m[plural] {
        Value::Array(a) => a.iter().filter_map(|x| x.as_str()).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
        Value::String(s) if !s.trim().is_empty() => vec![s.trim().to_string()],
        _ => vec![],
    };
    if let Some(s) = m[singular].as_str().map(str::trim).filter(|s| !s.is_empty()) {
        v.push(s.to_string());
    }
    let mut vistos = HashSet::new();
    v.retain(|x| vistos.insert(x.clone()));
    v
}

fn texto(m: &Value, k: &str) -> Option<String> {
    m[k].as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

/// "AAAA-MM-DD" → meia-noite local, em ms.
fn meia_noite(d: &str) -> Option<i64> {
    use chrono::{Local, TimeZone};
    let nd = chrono::NaiveDate::parse_from_str(d.get(..10)?, "%Y-%m-%d").ok()?;
    Local.from_local_datetime(&nd.and_hms_opt(0, 0, 0)?).earliest().map(|x| x.timestamp_millis())
}

fn eh_aula(p: &std::path::Path) -> bool {
    p.extension().and_then(|x| x.to_str()).map_or(false, |x| x.eq_ignore_ascii_case("html") || x.eq_ignore_ascii_case("htm"))
}

impl Banco {
    /// Atualiza o índice `aulas` com o que há em `aulas/` (só relê arquivo novo ou alterado).
    pub fn reindexar_aulas(&self) -> Result<()> {
        let dir = self.pasta.join("aulas");
        let mut vistos = HashSet::new();
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                if !p.is_file() || !eh_aula(&p) {
                    continue;
                }
                let Some(nome) = p.file_name().map(|x| x.to_string_lossy().to_string()) else { continue };
                let md = e.metadata()?;
                let ms = |t: std::io::Result<std::time::SystemTime>| t.ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64);
                let mtime = ms(md.modified()).unwrap_or(0);
                let tamanho = md.len() as i64;
                // D-042: desde quando a aula está na pasta (o menor entre criação e modificação)
                let no_disco = ms(md.created()).map_or(mtime, |c| c.min(mtime));
                vistos.insert(nome.clone());
                let atual: Option<(i64, i64, Option<i64>)> = self
                    .c
                    .query_row("SELECT mtime, tamanho, criada FROM aulas WHERE arquivo = ?1", [&nome], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                    .optional()?;
                let criada_antes = atual.and_then(|a| a.2);
                if atual.map_or(false, |a| (a.0, a.1) == (mtime, tamanho)) && criada_antes.is_some() {
                    continue;
                }
                let html = String::from_utf8_lossy(&std::fs::read(&p)?).to_string();
                let (meta, erro) = match ler_metadados(&html) {
                    Ok(m) => (m, None),
                    Err(e) => (None, Some(e)),
                };
                // a data `criada` do bloco (meia-noite local) também vale: a aula pode ter sido copiada depois
                let do_bloco = meta.as_ref().and_then(|m| texto(m, "criada")).and_then(|d| meia_noite(&d));
                let criada = [Some(no_disco), criada_antes, do_bloco].into_iter().flatten().min();
                self.c.execute(
                    "INSERT OR REPLACE INTO aulas (arquivo, mtime, tamanho, titulo, meta, erro, indexado, criada) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                    params![nome, mtime, tamanho, ler_titulo(&html), meta.map(|v| v.to_string()), erro, agora(), criada],
                )?;
            }
        }
        // arquivo que saiu da pasta sai do índice (o índice é só cache; a aula é o arquivo)
        let todos: Vec<String> = self.c.prepare("SELECT arquivo FROM aulas")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        for a in todos.iter().filter(|a| !vistos.contains(*a)) {
            self.c.execute("DELETE FROM aulas WHERE arquivo = ?1", [a])?;
        }
        Ok(())
    }

    /// QUESTÕES DE TREINO DE AULA (D-042) → instante em que a primeira aula que as lista apareceu
    /// na pasta. São as do campo `pratica` do bloco; aula sem esse campo (as antigas): as questões
    /// de origem `ia` do campo `questoes` (a questão que a aula explica costuma ser oficial; o
    /// treino é sempre de IA). Resposta dada depois desse instante não conta no rating, e a avulsa
    /// e o sob medida não escolhem essas questões.
    pub fn questoes_de_aula(&self) -> Result<HashMap<String, i64>> {
        self.reindexar_aulas()?;
        let linhas: Vec<(Option<String>, Option<i64>, i64)> = self
            .c
            .prepare("SELECT meta, criada, mtime FROM aulas WHERE meta IS NOT NULL")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut out: HashMap<String, i64> = HashMap::new();
        for (meta, criada, mtime) in linhas {
            let Some(m) = meta.and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { continue };
            let desde = criada.unwrap_or(mtime);
            for q in self.pratica_da_aula(&m)? {
                let e = out.entry(q).or_insert(desde);
                *e = (*e).min(desde);
            }
        }
        Ok(out)
    }

    /// Ids das questões de treino de uma aula (ver `questoes_de_aula`).
    fn pratica_da_aula(&self, m: &Value) -> Result<Vec<String>> {
        let pratica = lista(m, "pratica", "pratica");
        if !pratica.is_empty() {
            return Ok(pratica);
        }
        let mut out = Vec::new();
        for q in lista(m, "questoes", "questao") {
            let origem: Option<String> = self.c.query_row("SELECT origem FROM questoes WHERE id = ?1", [&q], |r| r.get(0)).optional()?.flatten();
            if origem.as_deref() == Some("ia") {
                out.push(q);
            }
        }
        Ok(out)
    }

    /// Biblioteca de aulas, filtrada, mais recentes primeiro.
    pub fn aulas(&self, f: &FiltroAulas) -> Result<Vec<Value>> {
        self.reindexar_aulas()?;
        let linhas: Vec<(String, i64, Option<String>, Option<String>, Option<String>)> = self
            .c
            .prepare("SELECT arquivo, mtime, titulo, meta, erro FROM aulas ORDER BY mtime DESC, arquivo")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut out = Vec::new();
        for (arquivo, mtime, titulo, meta, erro) in linhas {
            let a = self.montar_aula(&arquivo, mtime, titulo, meta.as_deref(), erro, f.usuario)?;
            if passa(&a, f) {
                out.push(a);
            }
        }
        Ok(out)
    }

    /// Aulas ligadas a uma questão (a sessão e o `prompt_estudo` usam).
    pub fn aulas_da_questao(&self, questao: &str, usuario: Option<i64>) -> Result<Vec<Value>> {
        self.aulas(&FiltroAulas { questao: Some(questao.to_string()), usuario, ..Default::default() })
    }

    /// Uma aula pelo nome do arquivo (só as que estão no índice: nada de caminho arbitrário).
    pub fn aula(&self, arquivo: &str, usuario: Option<i64>) -> Result<Value> {
        self.aulas(&FiltroAulas { usuario, ..Default::default() })?
            .into_iter()
            .find(|a| a["arquivo"] == arquivo)
            .ok_or_else(|| anyhow!("aula '{arquivo}' não está em aulas/"))
    }

    fn montar_aula(&self, arquivo: &str, mtime: i64, titulo_html: Option<String>, meta: Option<&str>, erro: Option<String>, usuario: Option<i64>) -> Result<Value> {
        let m: Value = meta.and_then(|s| serde_json::from_str(s).ok()).unwrap_or(Value::Null);
        let qids = lista(&m, "questoes", "questao");
        let mut taxons = lista(&m, "taxons", "taxon");
        let mut concursos = lista(&m, "concursos", "concurso");
        let mut questoes = Vec::new();
        for q in &qids {
            let r: Option<(Option<String>, Option<String>, Option<String>)> = self
                .c
                .query_row("SELECT concurso, assunto, taxon FROM questoes WHERE id = ?1", [q], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .optional()?;
            let respondida = match usuario {
                Some(u) => Some(self.c.query_row("SELECT COUNT(*) FROM questoes_vistas WHERE usuario = ?1 AND questao = ?2", params![u, q], |r| r.get::<_, i64>(0))? > 0),
                None => None,
            };
            let (concurso, assunto, taxon) = r.clone().unwrap_or_default();
            // o que a aula não disse, a questão diz
            if let Some(c) = &concurso {
                if !concursos.contains(c) {
                    concursos.push(c.clone());
                }
            }
            if let Some(t) = &taxon {
                if !taxons.contains(t) {
                    taxons.push(t.clone());
                }
            }
            let assunto_nome = match (&concurso, &assunto) {
                (Some(c), Some(a)) => self.concurso(c).ok().map(|cc| cc.nome_assunto(a)),
                _ => None,
            };
            questoes.push(json!({"id": q, "existe": r.is_some(), "concurso": concurso, "assunto": assunto, "assunto_nome": assunto_nome,
                "taxon": taxon, "respondida": respondida}));
        }
        let taxons_v: Vec<Value> = taxons.iter().map(|t| json!({"id": t, "caminho": self.caminho_taxon(t).unwrap_or_default()})).collect();
        let concursos_v: Vec<Value> = concursos
            .iter()
            .map(|c| {
                let nome = self.concurso(c).ok().map(|cc| if cc.spec.curto.is_empty() { cc.spec.nome.clone() } else { cc.spec.curto.clone() });
                json!({"id": c, "nome": nome.unwrap_or_else(|| c.clone())})
            })
            .collect();
        let nao_respondidas: Vec<&String> = qids.iter().zip(&questoes).filter(|(_, q)| q["respondida"] == false).map(|(id, _)| id).collect();
        // D-042: o treino da aula não mexe no rating; o progresso aparece aqui
        let pratica = if m.is_object() { self.pratica_da_aula(&m)? } else { vec![] };
        let treino = match usuario {
            Some(u) if !pratica.is_empty() => {
                let (mut respondidas, mut certas) = (0, 0);
                for q in &pratica {
                    let y: Option<Option<f64>> = self
                        .c
                        .query_row("SELECT y FROM respostas_validas WHERE usuario = ?1 AND questao = ?2 AND resposta IS NOT NULL ORDER BY t, id LIMIT 1", params![u, q], |r| r.get(0))
                        .optional()?;
                    if let Some(y) = y {
                        respondidas += 1;
                        certas += y.map_or(0, |v| (v >= 0.5) as i32);
                    }
                }
                json!({"total": pratica.len(), "respondidas": respondidas, "certas": certas})
            }
            _ => Value::Null,
        };
        let titulo = texto(&m, "titulo").or(titulo_html).unwrap_or_else(|| arquivo.trim_end_matches(".html").trim_end_matches(".htm").to_string());
        Ok(json!({
            "arquivo": arquivo,
            "relativo": format!("aulas/{arquivo}"),
            "caminho": self.pasta.join("aulas").join(arquivo).to_string_lossy(),
            "modificado": mtime,
            "titulo": titulo,
            "resumo": texto(&m, "resumo"),
            "estado": texto(&m, "estado"),
            "criada": texto(&m, "criada"),
            "atualizada": texto(&m, "atualizada"),
            "continuacao": texto(&m, "continuacao"),
            "questoes": questoes,
            "taxons": taxons_v,
            "concursos": concursos_v,
            "metadados": m.is_object(),
            "erro": erro,
            "vinculada": !qids.is_empty() || !taxons.is_empty() || !concursos.is_empty(),
            "nao_respondidas": nao_respondidas,
            "pratica": pratica,
            "treino": treino,
        }))
    }
}

/// A aula passa nos filtros?
fn passa(a: &Value, f: &FiltroAulas) -> bool {
    let tem = |lista: &str, campo: &str, alvo: &str| a[lista].as_array().map_or(false, |v| v.iter().any(|x| x[campo] == alvo));
    if let Some(c) = f.concurso.as_deref().filter(|s| !s.is_empty()) {
        if !tem("concursos", "id", c) {
            return false;
        }
    }
    if let Some(t) = f.taxon.as_deref().filter(|s| !s.is_empty()) {
        let sub = format!("{t}.");
        let ok = a["taxons"].as_array().map_or(false, |v| v.iter().filter_map(|x| x["id"].as_str()).any(|x| x == t || x.starts_with(&sub)));
        if !ok {
            return false;
        }
    }
    if let Some(s) = f.assunto.as_deref().filter(|s| !s.is_empty()) {
        if !tem("questoes", "assunto", s) {
            return false;
        }
    }
    if let Some(q) = f.questao.as_deref().filter(|s| !s.is_empty()) {
        if !tem("questoes", "id", q) {
            return false;
        }
    }
    match f.estado.as_deref().filter(|s| !s.is_empty()) {
        Some("sem-vinculo") if a["vinculada"] == true => return false,
        Some(e) if e != "sem-vinculo" && a["estado"] != e => return false,
        _ => {}
    }
    if let Some(t) = f.texto.as_deref().map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()) {
        let mut feno = String::new();
        for k in ["titulo", "resumo", "continuacao", "arquivo"] {
            feno.push_str(a[k].as_str().unwrap_or(""));
            feno.push('\n');
        }
        for q in a["questoes"].as_array().into_iter().flatten() {
            feno.push_str(&format!("{} {}\n", q["id"].as_str().unwrap_or(""), q["assunto_nome"].as_str().unwrap_or("")));
        }
        for x in a["taxons"].as_array().into_iter().flatten() {
            feno.push_str(&format!("{} {}\n", x["id"].as_str().unwrap_or(""), x["caminho"].as_array().into_iter().flatten().filter_map(|n| n.as_str()).collect::<Vec<_>>().join(" ")));
        }
        if !feno.to_lowercase().contains(&t) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_bloco_de_metadados() {
        let html = r#"<!doctype html><html><head><title>Data focal &amp; desconto</title>
            <SCRIPT type="application/json" id='summa-aula'> {"versao":1,"questoes":["q1"],"estado":"em-andamento"} </SCRIPT>
            <script>var x = 1;</script></head><body></body></html>"#;
        let m = ler_metadados(html).unwrap().unwrap();
        assert_eq!(m["questoes"][0], "q1");
        assert_eq!(m["estado"], "em-andamento");
        assert_eq!(ler_titulo(html).as_deref(), Some("Data focal & desconto"));
        // sem bloco: aula antiga, sem vínculo
        assert_eq!(ler_metadados("<html><script>alert(1)</script></html>").unwrap(), None);
        // bloco quebrado: erro explicado (não derruba a lista)
        assert!(ler_metadados(r#"<script type="application/json" id="summa-aula">{"questoes": [</script>"#).unwrap_err().contains("inválido"));
        assert!(ler_metadados(r#"<script id="summa-aula">[1,2]</script>"#).is_err());
    }

    #[test]
    fn lista_aceita_texto_ou_lista() {
        let m = json!({"questoes": ["a", "b", "a"], "questao": "c", "taxon": "x"});
        assert_eq!(lista(&m, "questoes", "questao"), vec!["a", "b", "c"]);
        assert_eq!(lista(&m, "taxons", "taxon"), vec!["x"]);
        assert!(lista(&json!(null), "questoes", "questao").is_empty());
    }
}
