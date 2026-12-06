//! O banco local: conexão, usuários, concursos, questões e busca.

use crate::esquema;
use crate::importar::agora;
use anyhow::{anyhow, Result};
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use summa_motor::medida::{b_do_nivel, b_do_rotulo, param};
use summa_motor::regras;
use summa_motor::spec::{chance_acaso, Chave};
use summa_motor::{Concurso, Spec};

/// Informação de uma questão que o motor precisa (sem texto).
#[derive(Debug, Clone)]
pub struct ItemInfo {
    pub id: String,
    pub concurso: Option<String>,
    pub disciplina: Option<String>,
    pub assunto: Option<String>,
    pub taxon: Option<String>,
    pub tipo: String,
    pub c: f64,
    pub b: f64,
    pub vb: f64,
    pub anulada: bool,
    pub correta: Option<String>,
    /// Banca da questão, normalizada (D-043): a da própria questão se ela é oficial; senão a do
    /// concurso para o qual foi escrita (questão de professor ou de IA imita a banca dele).
    pub banca: Option<String>,
    /// Nível de dificuldade dado pela IA com protocolo (média das classificações, 1–5; D-046).
    pub nivel_ia: Option<f64>,
    /// (b, vb) que a questão teria SEM a classificação da IA: só existe quando a classificação
    /// está em uso. Serve à auditoria com × sem (a classificação ajuda a prever o acerto?).
    pub sem_ia: Option<(f64, f64)>,
}

impl ItemInfo {
    /// Onde o modelo de conhecimento guarda esta questão: (disciplina, nó).
    pub fn chave(&self) -> (String, String) {
        if let Some(t) = &self.taxon {
            let raiz = t.split('.').next().unwrap_or(t).to_string();
            return (raiz, t.clone());
        }
        let c = self.concurso.as_deref().unwrap_or("livre");
        (
            format!("{c}/{}", self.disciplina.as_deref().unwrap_or("?")),
            format!("{c}/{}", self.assunto.as_deref().unwrap_or("?")),
        )
    }
}

/// Nome da banca sem variação de escrita: "Fundação Cesgranrio", "CESGRANRIO" e "Cesgranrio
/// (estilo)" viram "cesgranrio"; "Cespe/UnB" e "CEBRASPE" viram "cebraspe" (o Cespe virou o
/// Cebraspe em 2013). Serve para juntar questões da mesma banca de concursos diferentes (D-043).
pub fn normalizar_banca(nome: &str) -> String {
    let t: String = nome
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect();
    for (chave, nome) in [("cesgranrio", "cesgranrio"), ("cebraspe", "cebraspe"), ("cespe", "cebraspe"), ("fgv", "fgv"), ("getulio vargas", "fgv"), ("fcc", "fcc"), ("carlos chagas", "fcc"), ("vunesp", "vunesp"), ("quadrix", "quadrix"), ("aocp", "aocp"), ("ibfc", "ibfc"), ("idecan", "idecan")] {
        if t.contains(chave) {
            return nome.to_string();
        }
    }
    t.split(['(', '/']).next().unwrap_or("").trim().to_string()
}

/// As questões que servem a um concurso (D-043): as dele e as de outros concursos da MESMA
/// banca, no mesmo formato, cujo nó da taxonomia cai num assunto do edital dele.
/// questão → (assunto do edital, é do próprio concurso?).
#[derive(Debug, Default)]
pub struct Pool {
    pub mapa: HashMap<String, (String, bool)>,
}

impl Pool {
    /// Assunto do edital que esta questão treina (própria ou da mesma banca).
    pub fn assunto(&self, id: &str) -> Option<&str> {
        self.mapa.get(id).map(|x| x.0.as_str())
    }
    /// Assunto, se a questão entra nas escolhas automáticas: as próprias sempre; as de outro
    /// concurso só com `com_banca` (preferência do atleta, ligada por padrão).
    pub fn serve(&self, id: &str, com_banca: bool) -> Option<&str> {
        self.mapa.get(id).filter(|x| x.1 || com_banca).map(|x| x.0.as_str())
    }
    pub fn de_fora(&self, com_banca: bool) -> usize {
        if com_banca { self.mapa.values().filter(|x| !x.1).count() } else { 0 }
    }
}

pub fn rotulo_dificuldade(b: f64) -> &'static str {
    if b < -0.5 {
        "fácil"
    } else if b > 0.5 {
        "difícil"
    } else {
        "média"
    }
}

/// Menor tempo em que dá para LER a questão (enunciado + alternativas; o texto-base fica de
/// fora, porque costuma ser lido uma vez para várias questões). Leitura dinâmica rápida é
/// ~700–900 palavras por minuto; aqui, 15 palavras por segundo (900/min), entre 1,5 s e 8 s.
/// Confirmar antes disso é marcar sem ler: a tela pergunta antes de mostrar o gabarito (D-034).
pub fn leitura_minima_ms(enunciado: &str, alternativas: Option<&Value>) -> i64 {
    let mut palavras = enunciado.split_whitespace().count();
    if let Some(o) = alternativas.and_then(|a| a.as_object()) {
        palavras += o.values().filter_map(|v| v.as_str()).map(|t| t.split_whitespace().count()).sum::<usize>();
    }
    ((palavras as f64 * 1000.0 / 15.0).round() as i64).clamp(1500, 8000)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Usuario {
    pub id: i64,
    pub nome: String,
    pub cor: Option<String>,
    pub criado: i64,
    pub concurso_ativo: Option<String>,
    pub config: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResumoConcurso {
    pub id: String,
    pub nome: String,
    pub curto: String,
    pub banca: String,
    pub cargo: String,
    pub data_prova: Option<String>,
    pub questoes: i64,
    pub provas: i64,
}

pub struct Banco {
    pub c: Connection,
    pub pasta: PathBuf,
    cache_concursos: RefCell<HashMap<String, Arc<Concurso>>>,
    cache_itens: RefCell<Option<Arc<HashMap<String, ItemInfo>>>>,
    cache_pool: RefCell<HashMap<String, Arc<Pool>>>,
    /// A pasta era nova e nasceu agora com o pacote inicial (semente): a tela dá as boas-vindas.
    pub plantada: bool,
}

impl Banco {
    /// Abre (ou cria) a pasta do atleta e o banco. Pasta nova (sem `summa.db`) nasce com o
    /// pacote inicial instalado com o programa (`semente.rs`): questões, provas, aulas e imagens.
    pub fn abrir(pasta: &Path) -> Result<Banco> {
        std::fs::create_dir_all(pasta)?;
        let plantada = match crate::semente::semente_padrao() {
            Some(s) => crate::semente::plantar(&s, pasta)?,
            None => false,
        };
        let c = Connection::open(pasta.join("summa.db"))?;
        // Antes de mexer em qualquer arquivo da pasta: um programa mais velho que o banco não
        // pode nem "atualizar" os modelos (voltaria as habilidades da IA para a versão velha).
        esquema::conferir_versao(&c)?;
        crate::pasta::preparar(pasta)?;
        let antes = esquema::versao_do_banco(&c)?;
        esquema::migrar(&c)?;
        let mut b = Banco { c, pasta: pasta.to_path_buf(), cache_concursos: RefCell::new(HashMap::new()), cache_itens: RefCell::new(None), cache_pool: RefCell::new(HashMap::new()), plantada };
        if antes > 0 && antes < 7 {
            // v5 (D-028) e v6 (D-034) mudaram o que torna uma questão "já vista", e v7 (D-042) tirou
            // do rating o treino de aula: refaz as marcas de 1ª resposta e "conta no rating" e
            // grava um ponto novo no gráfico do rating com o valor certo.
            b.refazer_marcas_de_todos()?;
        }
        Ok(b)
    }

    /// Banco em memória (testes).
    pub fn em_memoria() -> Result<Banco> {
        let c = Connection::open_in_memory()?;
        esquema::migrar(&c)?;
        Ok(Banco { c, pasta: PathBuf::from("."), cache_concursos: RefCell::new(HashMap::new()), cache_itens: RefCell::new(None), cache_pool: RefCell::new(HashMap::new()), plantada: false })
    }

    pub fn limpar_cache(&self) {
        self.cache_concursos.borrow_mut().clear();
        *self.cache_itens.borrow_mut() = None;
        self.cache_pool.borrow_mut().clear();
    }

    /// Preferência do atleta: questões da mesma banca de outros concursos entram na ranqueada,
    /// no sob medida e nos pontos fracos (D-043; ligada por padrão).
    pub fn usa_pool_banca(&self, usuario: i64) -> bool {
        self.usuario(usuario).ok().and_then(|u| u.config.get("pool_banca").and_then(|x| x.as_bool())).unwrap_or(true)
    }

    /// As questões que servem ao concurso (D-043). Para cada nó da taxonomia, o assunto do
    /// edital em que ele mais aparece nas questões do próprio concurso (ou o que a spec declara
    /// em `taxon`); questão de outro concurso entra se for da mesma banca, do mesmo formato da
    /// disciplina e de um desses nós.
    pub fn pool(&self, concurso: &str) -> Result<Arc<Pool>> {
        if let Some(p) = self.cache_pool.borrow().get(concurso) {
            return Ok(p.clone());
        }
        let cc = self.concurso(concurso)?;
        let itens = self.itens()?;
        let banca = normalizar_banca(&cc.spec.banca);
        // nó da taxonomia -> (assunto, peso)
        let mut do_no: HashMap<String, (String, f64)> = HashMap::new();
        let mut pesar = |no: &str, a: &str, peso: f64| {
            let e = do_no.entry(no.to_string()).or_insert((a.to_string(), 0.0));
            if peso > e.1 {
                *e = (a.to_string(), peso);
            }
        };
        for (a, chaves) in &cc.mapa {
            for k in chaves {
                if !k.no.contains('/') {
                    pesar(&k.no, a, k.peso);
                }
            }
        }
        for d in &cc.spec.disciplinas {
            for a in &d.assuntos {
                for t in &a.taxon {
                    pesar(t, &a.id, 1e6);
                }
            }
        }
        let mut mapa = HashMap::new();
        for it in itens.values() {
            if it.concurso.as_deref() == Some(concurso) {
                if let Some(a) = it.assunto.as_ref().filter(|a| cc.ass.contains_key(*a)) {
                    mapa.insert(it.id.clone(), (a.clone(), true));
                }
                continue;
            }
            if banca.is_empty() || it.anulada || it.banca.as_deref() != Some(banca.as_str()) {
                continue;
            }
            let Some((a, _)) = it.taxon.as_ref().and_then(|t| do_no.get(t)) else { continue };
            let Some(ai) = cc.ass.get(a) else { continue };
            if cc.disc[ai.disc].tipo != it.tipo {
                continue;
            }
            mapa.insert(it.id.clone(), (a.clone(), false));
        }
        let p = Arc::new(Pool { mapa });
        self.cache_pool.borrow_mut().insert(concurso.to_string(), p.clone());
        Ok(p)
    }

    // ------------------------------------------------------------------ usuários
    pub fn listar_usuarios(&self) -> Result<Vec<Usuario>> {
        let mut st = self.c.prepare("SELECT id, nome, cor, criado, concurso_ativo, config FROM usuarios ORDER BY id")?;
        let v = st
            .query_map([], |r| {
                Ok(Usuario {
                    id: r.get(0)?,
                    nome: r.get(1)?,
                    cor: r.get(2)?,
                    criado: r.get(3)?,
                    concurso_ativo: r.get(4)?,
                    config: serde_json::from_str(&r.get::<_, String>(5)?).unwrap_or(json!({})),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn usuario(&self, id: i64) -> Result<Usuario> {
        self.listar_usuarios()?.into_iter().find(|u| u.id == id).ok_or_else(|| anyhow!("usuário {id} não existe"))
    }

    pub fn criar_usuario(&self, nome: &str, cor: Option<&str>) -> Result<i64> {
        let nome = nome.trim();
        if nome.is_empty() || nome.chars().count() > 40 {
            return Err(anyhow!("nome precisa ter de 1 a 40 caracteres"));
        }
        self.c.execute(
            "INSERT INTO usuarios (nome, cor, criado, config) VALUES (?1, ?2, ?3, ?4)",
            params![nome, cor, agora(), json!({ "inicio_plano": agora() }).to_string()],
        )?;
        Ok(self.c.last_insert_rowid())
    }

    pub fn renomear_usuario(&self, id: i64, nome: &str, cor: Option<&str>) -> Result<()> {
        self.c.execute("UPDATE usuarios SET nome = ?1, cor = COALESCE(?2, cor) WHERE id = ?3", params![nome.trim(), cor, id])?;
        Ok(())
    }

    /// Apaga o usuário e TUDO o que é dele (D-034): partidas, respostas, correções, gráfico do
    /// rating, cadernos, marcações, foco, vistas guardadas e o relatório em `saida/`. As questões
    /// e as aulas ficam (são de todos). Os reportes de questão ficam sem dono (usuario = 0),
    /// porque falam do banco de questões e podem estar segurando uma questão suspensa.
    /// Antes, uma cópia do banco vai para `backups/` (some no rodízio de 14).
    pub fn apagar_usuario(&mut self, usuario: i64) -> Result<Value> {
        let nome = self.usuario(usuario)?.nome;
        let copia = crate::pasta::backup_antes_de_apagar(&self.pasta)?;
        let tx = self.c.transaction()?;
        let respostas: i64 = tx.query_row("SELECT COUNT(*) FROM respostas WHERE usuario = ?1", [usuario], |r| r.get(0))?;
        let partidas: i64 = tx.query_row("SELECT COUNT(*) FROM sessoes WHERE usuario = ?1", [usuario], |r| r.get(0))?;
        for sql in [
            "DELETE FROM correcoes WHERE usuario = ?1",
            "DELETE FROM respostas WHERE usuario = ?1",
            "DELETE FROM sessao_itens WHERE sessao IN (SELECT id FROM sessoes WHERE usuario = ?1)",
            "DELETE FROM sessoes WHERE usuario = ?1",
            "DELETE FROM historico_rating WHERE usuario = ?1",
            "DELETE FROM caderno_itens WHERE caderno IN (SELECT id FROM cadernos WHERE usuario = ?1)",
            "DELETE FROM cadernos WHERE usuario = ?1",
            "DELETE FROM marcacoes WHERE usuario = ?1",
            "DELETE FROM foco WHERE usuario = ?1",
            "DELETE FROM vistas_guardadas WHERE usuario = ?1",
            "UPDATE reportes SET usuario = 0 WHERE usuario = ?1",
            "DELETE FROM usuarios WHERE id = ?1",
        ] {
            tx.execute(sql, [usuario])?;
        }
        tx.commit()?;
        // relatórios da IA deste usuário (`saida/desempenho-<id>-<concurso>.json`)
        let prefixo = format!("desempenho-{usuario}-");
        if let Ok(ls) = std::fs::read_dir(self.pasta.join("saida")) {
            for e in ls.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if n.starts_with(&prefixo) && n.ends_with(".json") {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        Ok(json!({"ok": true, "nome": nome, "partidas": partidas, "respostas": respostas,
            "copia": copia.map(|p| p.to_string_lossy().to_string())}))
    }

    pub fn definir_concurso_ativo(&self, usuario: i64, concurso: &str) -> Result<()> {
        self.c.execute("UPDATE usuarios SET concurso_ativo = ?1 WHERE id = ?2", params![concurso, usuario])?;
        // início do plano por concurso (para a data fictícia conservadora)
        let mut u = self.usuario(usuario)?;
        let chave = format!("inicio_plano:{concurso}");
        if u.config.get(&chave).is_none() {
            u.config[chave] = json!(agora());
            self.salvar_config(usuario, &u.config)?;
        }
        Ok(())
    }

    pub fn salvar_config(&self, usuario: i64, cfg: &Value) -> Result<()> {
        self.c.execute("UPDATE usuarios SET config = ?1 WHERE id = ?2", params![cfg.to_string(), usuario])?;
        Ok(())
    }

    // ------------------------------------------------------------------ concursos
    pub fn listar_concursos(&self) -> Result<Vec<ResumoConcurso>> {
        let mut st = self.c.prepare(
            "SELECT c.id, c.spec, (SELECT COUNT(*) FROM questoes q WHERE q.concurso = c.id),
                    (SELECT COUNT(*) FROM provas p WHERE p.concurso = c.id) FROM concursos c ORDER BY c.id",
        )?;
        let v = st
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v
            .into_iter()
            .map(|(id, spec, n, p)| {
                let s: Spec = serde_json::from_str(&spec).unwrap_or_default();
                ResumoConcurso {
                    id,
                    nome: s.nome.clone(),
                    curto: if s.curto.is_empty() { s.nome } else { s.curto },
                    banca: s.banca,
                    cargo: s.cargo,
                    data_prova: s.data_prova,
                    questoes: n,
                    provas: p,
                }
            })
            .collect())
    }

    pub fn spec_json(&self, id: &str) -> Result<Value> {
        let t: String = self
            .c
            .query_row("SELECT spec FROM concursos WHERE id = ?1", [id], |r| r.get(0))
            .optional()?
            .ok_or_else(|| anyhow!("concurso '{id}' não existe"))?;
        Ok(serde_json::from_str(&t)?)
    }

    /// Muda a data da prova de um concurso (AAAA-MM-DD ou vazio = sem data).
    pub fn definir_data_prova(&self, id: &str, data: Option<&str>) -> Result<()> {
        let mut v = self.spec_json(id)?;
        v["data_prova"] = data.filter(|d| !d.is_empty()).map(|d| json!(d)).unwrap_or(Value::Null);
        self.c.execute(
            "UPDATE concursos SET spec = ?1, data_prova = ?2, atualizado = ?3 WHERE id = ?4",
            params![v.to_string(), data, agora(), id],
        )?;
        self.limpar_cache();
        Ok(())
    }

    /// Nota guardada de uma partida, pronta para a tela (D-042). Ganha `parcial` e
    /// `questoes_edital`: prova com menos de 80% das questões do edital (treino de aula, mini
    /// simulado) não tem veredito do edital, então sai sem "habilitado/eliminado", sem motivos e
    /// sem mínimos por bloco. Calculado na leitura: vale também para as notas já guardadas.
    pub fn nota_lida(&self, concurso: Option<&str>, nota: Option<String>) -> Option<Value> {
        let mut v = serde_json::from_str::<Value>(&nota?).ok()?;
        let cc = concurso.and_then(|c| self.concurso(c).ok());
        if let (Some(cc), Some(o)) = (cc, v.as_object_mut()) {
            let n: u64 = o.get("por_disc").and_then(|p| p.as_object()).map_or(0, |p| p.values().filter_map(|x| x["n"].as_u64()).sum());
            let parcial = !regras::prova_completa(&cc, n as u32);
            o.insert("parcial".into(), json!(parcial));
            o.insert("questoes_edital".into(), json!(regras::questoes_do_edital(&cc)));
            if parcial {
                o.insert("aprovado".into(), json!(false));
                o.insert("pendente".into(), json!(false));
                o.insert("motivos".into(), json!([]));
                o.insert("blocos".into(), json!([]));
            }
        }
        Some(v)
    }

    /// Concurso indexado + mapa para o modelo de conhecimento + dificuldade do banco.
    pub fn concurso(&self, id: &str) -> Result<Arc<Concurso>> {
        if let Some(c) = self.cache_concursos.borrow().get(id) {
            return Ok(c.clone());
        }
        let spec: Spec = serde_json::from_value(self.spec_json(id)?)?;
        let mut cc = Concurso::novo(spec);
        let itens = self.itens()?;
        let mut contagem: HashMap<String, HashMap<(String, String), f64>> = HashMap::new();
        let mut bs: HashMap<String, Vec<f64>> = HashMap::new();
        for it in itens.values() {
            if it.concurso.as_deref() != Some(id) || it.anulada {
                continue;
            }
            let Some(a) = &it.assunto else { continue };
            if !cc.ass.contains_key(a) {
                continue;
            }
            *contagem.entry(a.clone()).or_default().entry(it.chave()).or_default() += 1.0;
            bs.entry(a.clone()).or_default().push(it.b);
        }
        for (a, m) in contagem {
            let mut chaves: Vec<Chave> = m.into_iter().map(|((disc, no), peso)| Chave { disc, no, peso }).collect();
            chaves.sort_by(|x, y| y.peso.partial_cmp(&x.peso).unwrap());
            chaves.truncate(6);
            cc.mapa.insert(a, chaves);
        }
        for (a, v) in bs {
            let n = v.len() as f64;
            let m = v.iter().sum::<f64>() / n;
            let sd = if n > 1.0 { (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0)).sqrt() } else { 0.8 };
            cc.banco.insert(a, (m, sd.clamp(0.3, 1.2)));
        }
        let arc = Arc::new(cc);
        self.cache_concursos.borrow_mut().insert(id.to_string(), arc.clone());
        Ok(arc)
    }

    // ------------------------------------------------------------------ questões
    /// Todas as questões, só o que o motor precisa (cache).
    pub fn itens(&self) -> Result<Arc<HashMap<String, ItemInfo>>> {
        if let Some(i) = self.cache_itens.borrow().as_ref() {
            return Ok(i.clone());
        }
        let mut st = self.c.prepare(
            "SELECT id, concurso, disciplina, assunto, taxon, tipo, alternativas, dificuldade, b0, b, b_n, anulada, correta, suspensa, origem, banca,
                    (SELECT c.banca FROM concursos c WHERE c.id = questoes.concurso),
                    (SELECT avg(d.nivel) FROM dificuldades d WHERE d.questao = questoes.id) FROM questoes",
        )?;
        let mut mapa = HashMap::new();
        let rows = st.query_map([], |r| {
            let tipo: String = r.get(5)?;
            let alts: Option<String> = r.get(6)?;
            let k = alts.and_then(|a| serde_json::from_str::<Value>(&a).ok()).and_then(|v| v.as_object().map(|o| o.len() as u32)).unwrap_or(5);
            let dif: Option<String> = r.get(7)?;
            let b0: Option<f64> = r.get(8)?;
            let b: Option<f64> = r.get(9)?;
            let bn: i64 = r.get(10)?;
            // D-042: sem dificuldade medida, a de questão de IA é mais incerta (o nível é o que a IA disse)
            let origem: Option<String> = r.get(14)?;
            let vb0 = if origem.as_deref() == Some("ia") { param::VB_IA } else { param::VB };
            // D-043: oficial tem a banca dela; professor/IA imitam a banca do concurso
            let banca_q: Option<String> = r.get(15)?;
            let banca_c: Option<String> = r.get(16)?;
            let banca = if origem.as_deref() == Some("oficial") { banca_q.or(banca_c) } else { banca_c.or(banca_q) };
            // Ordem da dificuldade (D-046): calibrada pelas respostas (5+) > classificada pela
            // IA com protocolo > a priori do Órbita (`b0`) > rótulo do autor.
            let nivel_ia: Option<f64> = r.get(17)?;
            let base = match b0 {
                Some(b0) => (b0, vb0),
                None => (b_do_rotulo(dif.as_deref().unwrap_or("media")), vb0),
            };
            let ((bb, vb), sem_ia) = match (b, nivel_ia) {
                (Some(b), _) if bn >= 5 => ((b, (param::VB / (1.0 + bn as f64 / 10.0)).max(0.04)), None),
                (_, Some(n)) => ((b_do_nivel(n), param::VB_PROTOCOLO), Some(base)),
                _ => (base, None),
            };
            Ok(ItemInfo {
                id: r.get(0)?,
                concurso: r.get(1)?,
                disciplina: r.get(2)?,
                assunto: r.get(3)?,
                taxon: r.get(4)?,
                c: chance_acaso(&tipo, k),
                tipo,
                b: bb,
                vb,
                anulada: r.get::<_, i64>(11)? != 0 || r.get::<_, i64>(13)? != 0,
                correta: r.get(12)?,
                banca: banca.map(|b| normalizar_banca(&b)).filter(|b| !b.is_empty()),
                nivel_ia,
                sem_ia,
            })
        })?;
        for it in rows {
            let it = it?;
            mapa.insert(it.id.clone(), it);
        }
        let arc = Arc::new(mapa);
        *self.cache_itens.borrow_mut() = Some(arc.clone());
        Ok(arc)
    }

    /// Questão para a tela. Gabarito e comentário só com `revelar`.
    pub fn questao_tela(&self, id: &str, revelar: bool) -> Result<Value> {
        let row = self
            .c
            .query_row(
                "SELECT q.id, q.concurso, q.disciplina, q.assunto, q.taxon, q.tipo, q.enunciado, q.alternativas, q.correta, q.comentario,
                        q.base, q.texto_id, q.origem, q.autor, q.banca, q.ano, q.orgao, q.cargo, q.prova, q.anulada, q.desatualizada,
                        t.titulo, t.conteudo, t.fonte, q.extra
                 FROM questoes q LEFT JOIN textos t ON t.id = q.texto_id WHERE q.id = ?1",
                [id],
                |r| {
                    Ok(json!({
                        "id": r.get::<_, String>(0)?, "concurso": r.get::<_, Option<String>>(1)?, "disciplina": r.get::<_, Option<String>>(2)?,
                        "assunto": r.get::<_, Option<String>>(3)?, "taxon": r.get::<_, Option<String>>(4)?, "tipo": r.get::<_, String>(5)?,
                        "enunciado": r.get::<_, String>(6)?,
                        "alternativas": r.get::<_, Option<String>>(7)?.and_then(|a| serde_json::from_str::<Value>(&a).ok()),
                        "correta": r.get::<_, Option<String>>(8)?, "comentario": r.get::<_, Option<String>>(9)?, "base": r.get::<_, Option<String>>(10)?,
                        "texto_id": r.get::<_, Option<String>>(11)?, "origem": r.get::<_, Option<String>>(12)?, "autor": r.get::<_, Option<String>>(13)?,
                        "banca": r.get::<_, Option<String>>(14)?, "ano": r.get::<_, Option<i64>>(15)?, "orgao": r.get::<_, Option<String>>(16)?,
                        "cargo": r.get::<_, Option<String>>(17)?, "prova": r.get::<_, Option<String>>(18)?, "anulada": r.get::<_, i64>(19)? != 0,
                        "desatualizada": r.get::<_, Option<String>>(20)?,
                        "texto": r.get::<_, Option<String>>(22)?.map(|c| json!({"titulo": r.get::<_, Option<String>>(21).ok().flatten(), "conteudo": c, "fonte": r.get::<_, Option<String>>(23).ok().flatten()})),
                        "extra": r.get::<_, Option<String>>(24)?.and_then(|a| serde_json::from_str::<Value>(&a).ok()),
                    }))
                },
            )
            .optional()?
            .ok_or_else(|| anyhow!("questão '{id}' não existe"))?;
        let mut v = row;
        // nomes legíveis
        let itens = self.itens()?;
        if let Some(it) = itens.get(id) {
            v["dificuldade"] = json!(rotulo_dificuldade(it.b));
            v["b"] = json!(it.b);
        }
        if let Some(cid) = v["concurso"].as_str().map(String::from) {
            if let Ok(cc) = self.concurso(&cid) {
                if let Some(d) = v["disciplina"].as_str() {
                    if let Some(di) = cc.disc.iter().find(|x| x.id == d) {
                        v["disciplina_nome"] = json!(di.nome);
                    }
                }
                if let Some(a) = v["assunto"].as_str() {
                    v["assunto_nome"] = json!(cc.nome_assunto(a));
                }
                v["concurso_nome"] = json!(if cc.spec.curto.is_empty() { cc.spec.nome.clone() } else { cc.spec.curto.clone() });
            }
        }
        if let Some(t) = v["taxon"].as_str().map(String::from) {
            v["taxon_caminho"] = json!(self.caminho_taxon(&t)?);
        }
        v["leitura_min_ms"] = json!(leitura_minima_ms(v["enunciado"].as_str().unwrap_or(""), v.get("alternativas")));
        if !revelar {
            for k in ["correta", "comentario", "base"] {
                v[k] = Value::Null;
            }
            if let Some(e) = v.get_mut("extra").and_then(|e| e.as_object_mut()) {
                // revelam o gabarito: o espelho e o equívoco de cada alternativa errada
                for k in ["espelho", "distratores", "armadilha"] {
                    e.remove(k);
                }
            }
        }
        Ok(v)
    }

    /// Nomes do nó e dos ancestrais: ["Língua Portuguesa", "Sintaxe", "Crase"].
    pub fn caminho_taxon(&self, id: &str) -> Result<Vec<String>> {
        let mut out = Vec::new();
        let mut atual = Some(id.to_string());
        let mut guarda = 0;
        while let Some(a) = atual {
            guarda += 1;
            if guarda > 8 {
                break;
            }
            let r: Option<(String, Option<String>)> =
                self.c.query_row("SELECT nome, pai FROM taxon WHERE id = ?1", [&a], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
            match r {
                Some((nome, pai)) => {
                    out.push(nome);
                    atual = pai;
                }
                None => break,
            }
        }
        out.reverse();
        Ok(out)
    }

    pub fn nome_taxon(&self, id: &str) -> String {
        self.c.query_row("SELECT nome FROM taxon WHERE id = ?1", [id], |r| r.get(0)).unwrap_or_else(|_| id.to_string())
    }

    /// Busca com filtros (super filtro). Nunca devolve gabarito.
    pub fn buscar(&self, f: &Filtro) -> Result<Value> {
        let mut onde = vec!["q.suspensa = 0".to_string()];
        let mut ps: Vec<rusqlite::types::Value> = Vec::new();
        let mut add = |cond: &str, v: rusqlite::types::Value| {
            ps.push(v);
            onde.push(cond.replace('?', &format!("?{}", ps.len())));
        };
        use rusqlite::types::Value as V;
        if let Some(x) = &f.concurso {
            add("q.concurso = ?", V::Text(x.clone()));
        }
        if let Some(x) = &f.disciplina {
            add("q.disciplina = ?", V::Text(x.clone()));
        }
        if let Some(x) = &f.assunto {
            add("q.assunto = ?", V::Text(x.clone()));
        }
        if let Some(x) = &f.taxon {
            // os dois "?" viram o mesmo marcador numerado: o nó e todos os descendentes
            add("(q.taxon = ? OR q.taxon LIKE ? || '.%')", V::Text(x.clone()));
        }
        if let Some(x) = &f.banca {
            add("q.banca = ?", V::Text(x.clone()));
        }
        if let Some(x) = &f.origem {
            add("q.origem = ?", V::Text(x.clone()));
        }
        if let Some(x) = &f.tipo {
            add("q.tipo = ?", V::Text(x.clone()));
        }
        if let Some(x) = f.ano_min {
            add("q.ano >= ?", V::Integer(x));
        }
        if let Some(x) = f.ano_max {
            add("q.ano <= ?", V::Integer(x));
        }
        if let Some(x) = &f.texto {
            add("(q.enunciado LIKE '%' || ? || '%')", V::Text(x.clone()));
        }
        if !f.incluir_anuladas {
            onde.push("q.anulada = 0 AND q.desatualizada IS NULL".into());
        }
        if let (Some(u), Some(st)) = (f.usuario, f.estado.as_deref()) {
            let sub = match st {
                "nao-resolvidas" => Some(format!("NOT EXISTS (SELECT 1 FROM questoes_vistas r WHERE r.usuario = {u} AND r.questao = q.id)")),
                "erradas" => Some(format!("EXISTS (SELECT 1 FROM respostas_validas r WHERE r.usuario = {u} AND r.questao = q.id AND r.y < 0.5)")),
                "acertadas" => Some(format!("EXISTS (SELECT 1 FROM respostas_validas r WHERE r.usuario = {u} AND r.questao = q.id AND r.y >= 0.5)")),
                "marcadas" => Some(format!("EXISTS (SELECT 1 FROM marcacoes m WHERE m.usuario = {u} AND m.questao = q.id)")),
                _ => None,
            };
            if let Some(s) = sub {
                onde.push(s);
            }
        }
        let filtro_dif = f.dificuldade.clone();
        let where_sql = onde.join(" AND ");
        let total: i64 = self.c.query_row(&format!("SELECT COUNT(*) FROM questoes q WHERE {where_sql}"), params_from_iter(ps.iter()), |r| r.get(0))?;
        let lim = f.limite.unwrap_or(50).min(500);
        let off = f.offset.unwrap_or(0);
        // ordem de prioridade (D-026): todas as que passam no filtro, ordenadas pelo algoritmo
        let prioridade = f.ordem.as_deref() == Some("prioridade") && f.usuario.is_some();
        let cauda = if prioridade { "ORDER BY q.id".to_string() } else { format!("ORDER BY q.concurso, q.disciplina, q.id LIMIT {lim} OFFSET {off}") };
        let mut st = self.c.prepare(&format!(
            "SELECT q.id, q.concurso, q.disciplina, q.assunto, q.taxon, q.tipo, substr(q.enunciado, 1, 220), q.banca, q.ano, q.origem, q.cargo
             FROM questoes q WHERE {where_sql} {cauda}"
        ))?;
        let itens = self.itens()?;
        let mut lista: Vec<Value> = st
            .query_map(params_from_iter(ps.iter()), |r| {
                Ok(json!({
                    "id": r.get::<_, String>(0)?, "concurso": r.get::<_, Option<String>>(1)?, "disciplina": r.get::<_, Option<String>>(2)?,
                    "assunto": r.get::<_, Option<String>>(3)?, "taxon": r.get::<_, Option<String>>(4)?, "tipo": r.get::<_, String>(5)?,
                    "trecho": r.get::<_, String>(6)?, "banca": r.get::<_, Option<String>>(7)?, "ano": r.get::<_, Option<i64>>(8)?,
                    "origem": r.get::<_, Option<String>>(9)?, "cargo": r.get::<_, Option<String>>(10)?,
                }))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .map(|mut v| {
                if let Some(it) = v["id"].as_str().and_then(|i| itens.get(i)) {
                    v["dificuldade"] = json!(rotulo_dificuldade(it.b));
                }
                v
            })
            .filter(|v| filtro_dif.as_deref().map_or(true, |d| v["dificuldade"].as_str() == Some(d)))
            .collect();
        let mut total = total;
        if prioridade {
            let u = f.usuario.unwrap_or_default();
            let conc = f.concurso.clone().or_else(|| self.usuario(u).ok().and_then(|x| x.concurso_ativo));
            let ids: Vec<String> = lista.iter().filter_map(|v| v["id"].as_str().map(String::from)).collect();
            let n = ids.len();
            // semente fixa: a ordem não muda de uma página para a outra
            let mut rng = summa_motor::num::Rng::new(0x5EED ^ u as u64);
            let ordem = self.ordenar_por_valor(u, conc.as_deref(), ids, n, &mut rng)?;
            let pos: HashMap<String, usize> = ordem.into_iter().enumerate().map(|(i, id)| (id, i)).collect();
            lista.sort_by_key(|v| v["id"].as_str().and_then(|i| pos.get(i).copied()).unwrap_or(usize::MAX));
            total = lista.len() as i64;
            lista = lista.into_iter().enumerate().skip(off).take(lim).map(|(i, mut v)| { v["prioridade"] = json!(i + 1); v }).collect();
        }
        Ok(json!({ "total": total, "itens": lista, "limite": lim, "offset": off }))
    }

    /// Ids que passam no filtro (para montar treino/caderno), em ordem estável.
    pub fn ids_filtrados(&self, f: &Filtro, max: usize) -> Result<Vec<String>> {
        let mut f2 = f.clone();
        f2.limite = Some(500);
        f2.ordem = None; // quem chama ordena pelo algoritmo

        let mut out = Vec::new();
        let mut off = 0;
        loop {
            f2.offset = Some(off);
            let v = self.buscar(&f2)?;
            let itens = v["itens"].as_array().cloned().unwrap_or_default();
            if itens.is_empty() {
                break;
            }
            for i in &itens {
                if let Some(id) = i["id"].as_str() {
                    out.push(id.to_string());
                }
            }
            if out.len() >= max || itens.len() < 500 {
                break;
            }
            off += 500;
        }
        out.truncate(max);
        Ok(out)
    }

    /// Contagens gerais do banco.
    pub fn estatisticas(&self) -> Result<Value> {
        let n = |sql: &str| -> i64 { self.c.query_row(sql, [], |r| r.get(0)).unwrap_or(0) };
        let mut por_origem = serde_json::Map::new();
        let mut st = self.c.prepare("SELECT COALESCE(origem,'?'), COUNT(*) FROM questoes GROUP BY 1")?;
        for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
            let (k, v) = r?;
            por_origem.insert(k, json!(v));
        }
        Ok(json!({
            "questoes": n("SELECT COUNT(*) FROM questoes"),
            "provas": n("SELECT COUNT(*) FROM provas"),
            "concursos": n("SELECT COUNT(*) FROM concursos"),
            "textos": n("SELECT COUNT(*) FROM textos"),
            "respostas": n("SELECT COUNT(*) FROM respostas"),
            "usuarios": n("SELECT COUNT(*) FROM usuarios"),
            "taxon": n("SELECT COUNT(*) FROM taxon"),
            "por_origem": por_origem,
        }))
    }

    pub fn listar_provas(&self, concurso: Option<&str>, usuario: Option<i64>) -> Result<Vec<Value>> {
        let mut st = self.c.prepare(
            "SELECT p.id, p.concurso, p.titulo, p.descricao, p.duracao_min, (SELECT COUNT(*) FROM prova_itens i WHERE i.prova = p.id), p.ordem
             FROM provas p WHERE (?1 IS NULL OR p.concurso = ?1) ORDER BY p.concurso, p.ordem, p.id",
        )?;
        let v = st
            .query_map(params![concurso], |r| {
                Ok(json!({"id": r.get::<_, String>(0)?, "concurso": r.get::<_, Option<String>>(1)?, "titulo": r.get::<_, Option<String>>(2)?,
                    "descricao": r.get::<_, Option<String>>(3)?, "duracao_min": r.get::<_, Option<f64>>(4)?, "questoes": r.get::<_, i64>(5)?}))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut out = Vec::new();
        for mut p in v {
            if let Some(u) = usuario {
                let feita: Option<(i64, Option<String>)> = self
                    .c
                    .query_row(
                        "SELECT id, nota FROM sessoes WHERE usuario = ?1 AND prova = ?2 AND estado = 'finalizada' ORDER BY fim DESC LIMIT 1",
                        params![u, p["id"].as_str()],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                if let Some((sid, nota)) = feita {
                    let nota = self.nota_lida(p["concurso"].as_str(), nota);
                    p["feita"] = json!({"sessao": sid, "nota": nota.map(|n| json!({"pontos": n["pontos"], "max": n["max"], "aprovado": n["aprovado"], "parcial": n["parcial"]}))});
                }
            }
            out.push(p);
        }
        Ok(out)
    }

    pub fn arvore_taxon(&self) -> Result<Vec<Value>> {
        let mut st = self.c.prepare(
            "SELECT t.id, t.pai, t.nome, t.nivel, (SELECT COUNT(*) FROM questoes q WHERE q.taxon = t.id OR q.taxon LIKE t.id || '.%')
             FROM taxon t ORDER BY t.id",
        )?;
        let v = st
            .query_map([], |r| {
                Ok(json!({"id": r.get::<_, String>(0)?, "pai": r.get::<_, Option<String>>(1)?, "nome": r.get::<_, String>(2)?,
                    "nivel": r.get::<_, i64>(3)?, "questoes": r.get::<_, i64>(4)?}))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// Marca/desmarca uma questão (favorita, revisar, anotação).
    pub fn marcar(&self, usuario: i64, questao: &str, tipo: &str, texto: Option<&str>, ligar: bool) -> Result<()> {
        if ligar {
            self.c.execute(
                "INSERT OR REPLACE INTO marcacoes (usuario, questao, tipo, texto, t) VALUES (?1,?2,?3,?4,?5)",
                params![usuario, questao, tipo, texto, agora()],
            )?;
        } else {
            self.c.execute("DELETE FROM marcacoes WHERE usuario = ?1 AND questao = ?2 AND tipo = ?3", params![usuario, questao, tipo])?;
        }
        Ok(())
    }

    // ------------------------------------------------------------------ reportes
    /// Reporta uma questão. Com `suspender`, ela sai do treino e do rating (replay) até ser
    /// corrigida e reimportada (a IA lê os reportes com `summa reportes`).
    pub fn reportar(&self, usuario: i64, questao: &str, motivo: &str, texto: Option<&str>, suspender: bool) -> Result<i64> {
        self.c.execute(
            "INSERT INTO reportes (usuario, questao, motivo, texto, suspendeu, t) VALUES (?1,?2,?3,?4,?5,?6)",
            params![usuario, questao, motivo, texto, suspender as i32, agora()],
        )?;
        if suspender {
            self.c.execute("UPDATE questoes SET suspensa = 1 WHERE id = ?1", [questao])?;
            self.limpar_cache();
        }
        Ok(self.c.last_insert_rowid())
    }

    pub fn listar_reportes(&self, so_abertos: bool) -> Result<Vec<Value>> {
        let mut st = self.c.prepare(
            "SELECT r.id, r.usuario, r.questao, r.motivo, r.texto, r.suspendeu, r.estado, r.t, q.correta, substr(q.enunciado, 1, 300)
             FROM reportes r LEFT JOIN questoes q ON q.id = r.questao WHERE (?1 = 0 OR r.estado = 'aberto') ORDER BY r.t DESC",
        )?;
        let v = st
            .query_map([so_abertos as i32], |r| {
                Ok(json!({"id": r.get::<_, i64>(0)?, "usuario": r.get::<_, i64>(1)?, "questao": r.get::<_, String>(2)?, "motivo": r.get::<_, String>(3)?,
                    "texto": r.get::<_, Option<String>>(4)?, "suspendeu": r.get::<_, i64>(5)? != 0, "estado": r.get::<_, String>(6)?, "t": r.get::<_, i64>(7)?,
                    "gabarito_atual": r.get::<_, Option<String>>(8)?, "trecho": r.get::<_, Option<String>>(9)?}))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    // ------------------------------------------------------------------ cadernos
    pub fn criar_caderno(&self, usuario: i64, nome: &str, ids: &[String], filtro: Option<&Value>) -> Result<i64> {
        self.c.execute(
            "INSERT INTO cadernos (usuario, nome, filtro, criado) VALUES (?1, ?2, ?3, ?4)",
            params![usuario, nome, filtro.map(|f| f.to_string()), agora()],
        )?;
        let id = self.c.last_insert_rowid();
        for (i, q) in ids.iter().enumerate() {
            self.c.execute("INSERT OR IGNORE INTO caderno_itens (caderno, questao, ordem) VALUES (?1,?2,?3)", params![id, q, i as i64])?;
        }
        Ok(id)
    }

    pub fn listar_cadernos(&self, usuario: i64) -> Result<Vec<Value>> {
        let mut st = self.c.prepare(
            "SELECT c.id, c.nome, c.criado, (SELECT COUNT(*) FROM caderno_itens i WHERE i.caderno = c.id),
                    (SELECT COUNT(DISTINCT i.questao) FROM caderno_itens i JOIN respostas_validas r ON r.questao = i.questao AND r.usuario = c.usuario WHERE i.caderno = c.id)
             FROM cadernos c WHERE c.usuario = ?1 ORDER BY c.criado DESC",
        )?;
        let v = st
            .query_map([usuario], |r| {
                Ok(json!({"id": r.get::<_, i64>(0)?, "nome": r.get::<_, String>(1)?, "criado": r.get::<_, i64>(2)?,
                    "questoes": r.get::<_, i64>(3)?, "resolvidas": r.get::<_, i64>(4)?}))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn adicionar_ao_caderno(&self, caderno: i64, questao: &str) -> Result<()> {
        let n: i64 = self.c.query_row("SELECT COUNT(*) FROM caderno_itens WHERE caderno = ?1", [caderno], |r| r.get(0))?;
        self.c.execute("INSERT OR IGNORE INTO caderno_itens (caderno, questao, ordem) VALUES (?1,?2,?3)", params![caderno, questao, n])?;
        Ok(())
    }

    pub fn itens_caderno(&self, caderno: i64) -> Result<Vec<String>> {
        let mut st = self.c.prepare("SELECT questao FROM caderno_itens WHERE caderno = ?1 ORDER BY ordem")?;
        let v = st.query_map([caderno], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
        Ok(v)
    }

    // ------------------------------------------------------------------ foco (pomodoro, respiração)
    pub fn registrar_foco(&self, usuario: i64, tipo: &str, minutos: f64) -> Result<()> {
        self.c.execute("INSERT INTO foco (usuario, tipo, inicio, minutos) VALUES (?1,?2,?3,?4)", params![usuario, tipo, agora(), minutos])?;
        Ok(())
    }

    /// Minutos de foco de hoje por tipo, blocos de pomodoro de hoje e o total de cada um dos
    /// últimos 7 dias (o mais antigo primeiro; dias no fuso local).
    pub fn resumo_foco(&self, usuario: i64, t: i64) -> Result<serde_json::Value> {
        let dia = 86_400_000i64;
        let fim = crate::analise::fim_do_dia(t);
        let ini_hoje = fim - dia + 1;
        let mut st = self.c.prepare("SELECT tipo, inicio, minutos FROM foco WHERE usuario = ?1 AND inicio > ?2 AND inicio <= ?3")?;
        let linhas = st
            .query_map(params![usuario, fim - 7 * dia, fim], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, f64>(2)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut dias = [0.0f64; 7];
        let (mut hoje, mut blocos) = (serde_json::Map::new(), 0usize);
        for (tipo, inicio, min) in linhas {
            let k = ((fim - inicio) / dia).clamp(0, 6) as usize;
            dias[6 - k] += min;
            if inicio >= ini_hoje {
                let v = hoje.get(&tipo).and_then(|x| x.as_f64()).unwrap_or(0.0) + min;
                hoje.insert(tipo.clone(), serde_json::json!(v));
                if tipo == "pomodoro" { blocos += 1; }
            }
        }
        Ok(serde_json::json!({"hoje": hoje, "blocos": blocos, "dias": dias}))
    }
}

/// Filtro da busca (super filtro).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Filtro {
    pub usuario: Option<i64>,
    pub concurso: Option<String>,
    pub disciplina: Option<String>,
    pub assunto: Option<String>,
    pub taxon: Option<String>,
    pub banca: Option<String>,
    pub origem: Option<String>,
    pub tipo: Option<String>,
    pub dificuldade: Option<String>,
    pub ano_min: Option<i64>,
    pub ano_max: Option<i64>,
    pub texto: Option<String>,
    /// "nao-resolvidas" | "erradas" | "acertadas" | "marcadas"
    pub estado: Option<String>,
    #[serde(default)]
    pub incluir_anuladas: bool,
    /// "prioridade" = da questão que mais aumenta a chance de aprovação para a que menos (D-026).
    pub ordem: Option<String>,
    pub limite: Option<usize>,
    pub offset: Option<usize>,
}
