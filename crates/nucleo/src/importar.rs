//! IMPORTAÇÃO: pacotes de questões, specs de concurso, correções da IA e o banco do Órbita.
//!
//! Formatos aceitos (detecção automática, ver `docs/FORMATOS.md`):
//! 1. **Pacote Summa** `{"summa": 1, "tipo": "pacote", "questoes": [...], "textos": [...], "provas": [...]}`
//! 2. **Caderno do site Órbita** `{"id", "concurso", "tipo": "prova"|"banco", "questoes": [...]}`
//! 3. **Spec de concurso** `{"id", "disciplinas": [...]}` (sem `questoes`)
//! 4. **Correção da IA** `{"summa_correcao": 1, ...}`
//! 5. **Lista** `[ ... ]` de qualquer um dos anteriores.

use crate::banco::Banco;
use anyhow::{anyhow, bail, Context, Result};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Default, Serialize, Clone)]
pub struct Relatorio {
    pub questoes_novas: u32,
    pub questoes_atualizadas: u32,
    pub textos: u32,
    pub provas: u32,
    pub concursos: u32,
    pub correcoes: u32,
    pub taxon: u32,
    pub midias: u32,
    /// Classificações de dificuldade gravadas (pacote `dificuldades`, D-046).
    pub dificuldades: u32,
    pub avisos: Vec<String>,
    pub erros: Vec<String>,
}
impl Relatorio {
    pub fn somar(&mut self, o: Relatorio) {
        self.questoes_novas += o.questoes_novas;
        self.questoes_atualizadas += o.questoes_atualizadas;
        self.textos += o.textos;
        self.provas += o.provas;
        self.concursos += o.concursos;
        self.correcoes += o.correcoes;
        self.taxon += o.taxon;
        self.midias += o.midias;
        self.dificuldades += o.dificuldades;
        self.avisos.extend(o.avisos);
        self.erros.extend(o.erros);
    }
    pub fn resumo(&self) -> String {
        let dif = if self.dificuldades > 0 { format!(", {} dificuldades", self.dificuldades) } else { String::new() };
        format!(
            "{} questões novas, {} atualizadas, {} textos, {} provas, {} concursos, {} correções, {} imagens{dif}, {} erros",
            self.questoes_novas, self.questoes_atualizadas, self.textos, self.provas, self.concursos, self.correcoes, self.midias, self.erros.len()
        )
    }
}

/// Versão do protocolo de classificação de dificuldade pela IA (D-046). Mudou a régua? Nova
/// versão, para nunca misturar níveis de réguas diferentes.
pub const PROTOCOLO_DIFICULDADE: &str = "ancoras-1";

/// Enriquecimento opcional por questão (ex.: camada `meta/questoes.json` do Órbita).
pub type Enriquecimento = HashMap<String, Value>;

pub fn id_valido(id: &str) -> bool {
    !id.is_empty() && id.len() <= 160 && id.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:".contains(c))
}

fn s(v: &Value, k: &str) -> Option<String> {
    match v.get(k) {
        Some(Value::String(x)) if !x.trim().is_empty() => Some(x.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

/// "inedita" no Órbita = feita por IA; "curso" = feita por professor de curso.
pub fn normalizar_origem(o: &str) -> &'static str {
    match o.to_lowercase().as_str() {
        "oficial" | "banca" => "oficial",
        "curso" | "professor" | "cursinho" => "professor",
        "adaptada" => "adaptada",
        "inedita" | "inédita" | "ia" | "gerada" => "ia",
        _ => "ia",
    }
}

pub fn hash_questao(enunciado: &str, alternativas: Option<&Value>) -> String {
    let mut t: String = enunciado.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    if let Some(Value::Object(m)) = alternativas {
        for (_, v) in m {
            if let Some(x) = v.as_str() {
                t.extend(x.to_lowercase().chars().filter(|c| c.is_alphanumeric()));
            }
        }
    }
    let h = Sha256::digest(t.as_bytes());
    h.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// Valida uma questão; devolve o tipo normalizado.
pub fn validar_questao(q: &Value) -> Result<String> {
    let id = s(q, "id").ok_or_else(|| anyhow!("questão sem id"))?;
    if !id_valido(&id) {
        bail!("{id}: id inválido (use letras, números, - _ . :)");
    }
    let tipo = s(q, "tipo").unwrap_or_else(|| "me".into());
    let enun = s(q, "enunciado").ok_or_else(|| anyhow!("{id}: sem enunciado"))?;
    if enun.trim().is_empty() {
        bail!("{id}: enunciado vazio");
    }
    match tipo.as_str() {
        "me" => {
            let alts = q.get("alternativas").and_then(|a| a.as_object()).ok_or_else(|| anyhow!("{id}: múltipla escolha sem alternativas"))?;
            if alts.len() < 2 || alts.len() > 6 {
                bail!("{id}: precisa de 2 a 6 alternativas");
            }
            let c = s(q, "correta").ok_or_else(|| anyhow!("{id}: sem gabarito (correta)"))?;
            if !alts.contains_key(&c) && q.get("anulada").and_then(|x| x.as_bool()) != Some(true) {
                bail!("{id}: gabarito {c} não é uma das alternativas");
            }
        }
        "ce" => {
            let c = s(q, "correta").ok_or_else(|| anyhow!("{id}: sem gabarito (C ou E)"))?;
            if c != "C" && c != "E" && q.get("anulada").and_then(|x| x.as_bool()) != Some(true) {
                bail!("{id}: no certo/errado o gabarito é C ou E");
            }
        }
        "disc" | "red" => {}
        outro => bail!("{id}: tipo '{outro}' desconhecido (me, ce, disc, red)"),
    }
    // distratores (opcional): o equívoco que cada alternativa ERRADA representa
    if let Some(d) = q.get("distratores").filter(|d| !d.is_null()) {
        let d = d.as_object().ok_or_else(|| anyhow!("{id}: 'distratores' deve ser um objeto {{\"A\": \"equívoco\"}}"))?;
        let correta = s(q, "correta");
        let alts = q.get("alternativas").and_then(|a| a.as_object());
        for (letra, v) in d {
            if Some(letra) == correta.as_ref() {
                bail!("{id}: 'distratores' descreve a alternativa correta ({letra}); só as erradas têm armadilha");
            }
            if tipo == "me" && alts.map_or(false, |a| !a.contains_key(letra)) {
                bail!("{id}: 'distratores' cita a alternativa {letra}, que não existe");
            }
            if v.as_str().map(str::trim).map_or(true, str::is_empty) && v.get("rotulo").and_then(|x| x.as_str()).is_none() {
                bail!("{id}: distrator {letra} sem rótulo do equívoco");
            }
        }
    }
    Ok(tipo)
}

impl Banco {
    /// Importa um arquivo .json (qualquer formato aceito).
    pub fn importar_arquivo(&mut self, caminho: &Path) -> Result<Relatorio> {
        let txt = fs::read_to_string(caminho).with_context(|| format!("não consegui ler {}", caminho.display()))?;
        let txt = txt.trim_start_matches('\u{feff}');
        let v: Value = serde_json::from_str(txt).with_context(|| format!("{}: JSON inválido", caminho.display()))?;
        let nome = caminho.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        let rel = self.importar_valor(&v, &nome, &HashMap::new(), &HashMap::new())?;
        let hash = format!("{:x}", Sha256::digest(txt.as_bytes()));
        self.c.execute(
            "INSERT INTO importacoes (arquivo, hash, t, resumo) VALUES (?1, ?2, ?3, ?4)",
            params![caminho.to_string_lossy(), hash, agora(), rel.resumo()],
        )?;
        Ok(rel)
    }

    /// Importa um valor JSON já lido.
    pub fn importar_valor(&mut self, v: &Value, nome: &str, enr: &Enriquecimento, textos_enr: &HashMap<String, Value>) -> Result<Relatorio> {
        if let Value::Array(lista) = v {
            let mut r = Relatorio::default();
            for (i, x) in lista.iter().enumerate() {
                r.somar(self.importar_valor(x, &format!("{nome}-{i}"), enr, textos_enr)?);
            }
            return Ok(r);
        }
        if v.get("summa_correcao").is_some() {
            return self.importar_correcao(v);
        }
        match v.get("tipo").and_then(|x| x.as_str()) {
            Some("taxonomia") if v.get("nos").is_some() => return self.importar_taxonomia(v),
            Some("midias") if v.get("arquivos").is_some() => return self.importar_midias(v),
            Some("dificuldades") => return self.importar_dificuldades(v),
            _ => {}
        }
        if v.get("disciplinas").is_some() && v.get("questoes").is_none() {
            return self.importar_spec(v);
        }
        if v.get("questoes").is_some() {
            return self.importar_pacote(v, nome, enr, textos_enr);
        }
        bail!("formato não reconhecido (esperado: pacote de questões, spec de concurso, correção ou dificuldades)")
    }

    /// Taxonomia canônica `{"summa": 1, "tipo": "taxonomia", "nos": [{"id", "pai", "nome", "nivel"}]}`
    /// (vem nos pacotes baixados do site Órbita).
    pub fn importar_taxonomia(&mut self, v: &Value) -> Result<Relatorio> {
        let mut rel = Relatorio::default();
        let Some(Value::Array(nos)) = v.get("nos") else { bail!("taxonomia sem 'nos'") };
        let tx = self.c.transaction()?;
        for n in nos {
            let Some(id) = s(n, "id").filter(|x| id_valido(x)) else { continue };
            tx.execute(
                "INSERT OR REPLACE INTO taxon (id, pai, nome, nivel) VALUES (?1, ?2, ?3, ?4)",
                params![id, s(n, "pai"), s(n, "nome").unwrap_or_default(), n.get("nivel").and_then(|x| x.as_i64()).unwrap_or(0)],
            )?;
            rel.taxon += 1;
        }
        tx.commit()?;
        self.limpar_cache();
        Ok(rel)
    }

    /// Imagens embutidas `{"summa": 1, "tipo": "midias", "arquivos": {"midia/<pasta>/<arq>.png": "<base64>"}}`:
    /// gravadas na pasta do atleta, só dentro de `midia/` e só imagens.
    pub fn importar_midias(&mut self, v: &Value) -> Result<Relatorio> {
        let mut rel = Relatorio::default();
        let Some(Value::Object(arqs)) = v.get("arquivos") else { bail!("midias sem 'arquivos'") };
        for (caminho, dados) in arqs {
            let ok_caminho = caminho.starts_with("midia/")
                && !caminho.contains("..")
                && !caminho.contains('\\')
                && !caminho.contains(':')
                && caminho.split('/').all(|p| !p.is_empty())
                && matches!(
                    caminho.rsplit('.').next().map(|e| e.to_lowercase()).as_deref(),
                    Some("png" | "jpg" | "jpeg" | "gif" | "webp")
                );
            if !ok_caminho {
                rel.erros.push(format!("imagem recusada (caminho inválido): {caminho}"));
                continue;
            }
            let Some(b64) = dados.as_str() else { continue };
            let bytes = match crate::api::de_base64(b64) {
                Ok(b) => b,
                Err(e) => {
                    rel.erros.push(format!("{caminho}: {e}"));
                    continue;
                }
            };
            let destino = self.pasta.join(caminho);
            if let Some(dir) = destino.parent() {
                fs::create_dir_all(dir)?;
            }
            fs::write(&destino, bytes)?;
            rel.midias += 1;
        }
        Ok(rel)
    }

    pub fn importar_spec(&mut self, v: &Value) -> Result<Relatorio> {
        let spec: summa_motor::Spec = serde_json::from_value(v.clone()).context("spec inválida")?;
        if !id_valido(&spec.id) {
            bail!("spec com id inválido");
        }
        if spec.disciplinas.is_empty() {
            bail!("{}: spec sem disciplinas", spec.id);
        }
        self.c.execute(
            "INSERT INTO concursos (id, spec, nome, banca, data_prova, atualizado) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET spec = excluded.spec, nome = excluded.nome, banca = excluded.banca,
             data_prova = excluded.data_prova, atualizado = excluded.atualizado",
            params![spec.id, serde_json::to_string(v)?, spec.nome, spec.banca, spec.data_prova, agora()],
        )?;
        self.limpar_cache();
        Ok(Relatorio { concursos: 1, ..Default::default() })
    }

    fn importar_pacote(&mut self, v: &Value, nome: &str, enr: &Enriquecimento, textos_enr: &HashMap<String, Value>) -> Result<Relatorio> {
        let mut rel = Relatorio::default();
        let pacote = s(v, "id").unwrap_or_else(|| nome.to_string());
        let concurso_pac = s(v, "concurso");
        let tx = self.c.transaction()?;
        // textos (ids locais ao arquivo viram "pacote:id")
        let mut mapa_textos: HashMap<String, String> = HashMap::new();
        if let Some(Value::Array(ts)) = v.get("textos") {
            for t in ts {
                let Some(tid) = s(t, "id") else { continue };
                let gid = if tid.contains(':') { tid.clone() } else { format!("{pacote}:{tid}") };
                let mut conteudo = s(t, "conteudo").unwrap_or_default();
                if let Some(e) = textos_enr.get(&gid) {
                    if let Some(c) = e.get("conteudo").and_then(|x| x.as_str()) {
                        conteudo = c.to_string();
                    }
                }
                tx.execute(
                    "INSERT INTO textos (id, titulo, conteudo, fonte) VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT(id) DO UPDATE SET titulo = excluded.titulo, conteudo = excluded.conteudo, fonte = excluded.fonte",
                    params![gid, s(t, "titulo"), conteudo, s(t, "fonte")],
                )?;
                mapa_textos.insert(tid, gid);
                rel.textos += 1;
            }
        }
        let mut itens_prova: Vec<(i64, String)> = Vec::new();
        if let Some(Value::Array(qs)) = v.get("questoes") {
            for (i, q) in qs.iter().enumerate() {
                // item que reaproveita questão de outro arquivo
                if let Some(r) = s(q, "ref") {
                    let numero = q.get("numero").and_then(|x| x.as_i64()).unwrap_or(i as i64 + 1);
                    itens_prova.push((numero, r));
                    continue;
                }
                let tipo = match validar_questao(q) {
                    Ok(t) => t,
                    Err(e) => {
                        rel.erros.push(e.to_string());
                        continue;
                    }
                };
                let id = s(q, "id").unwrap();
                let e = enr.get(&id).cloned().unwrap_or(Value::Null);
                let mut enunciado = s(q, "enunciado").unwrap();
                let mut alternativas = q.get("alternativas").cloned();
                // versão em texto de questão que só existia em imagem (camada do Órbita)
                if let Some(et) = e.get("enunciado_txt").and_then(|x| x.as_str()) {
                    let img = e.get("imagem").and_then(|x| x.as_str()).unwrap_or("");
                    let mostrar = e.get("mostrar_imagem").and_then(|x| x.as_bool()).unwrap_or(false);
                    enunciado = if mostrar && !img.is_empty() { format!("[[img:{img}]]\n{et}") } else { et.to_string() };
                }
                if let Some(at) = e.get("alt_txt").filter(|x| x.is_object()) {
                    alternativas = Some(at.clone());
                }
                let concurso = s(q, "concurso").or_else(|| concurso_pac.clone());
                let origem_bruta = s(&e, "origem").or_else(|| s(q, "origem")).or_else(|| s(q, "fonte")).unwrap_or_else(|| "ia".into());
                let origem = normalizar_origem(&origem_bruta);
                let taxon = match e.get("taxon").or_else(|| q.get("taxon")) {
                    Some(Value::String(t)) => Some(t.clone()),
                    Some(Value::Array(a)) => a.first().and_then(|x| x.get("id").and_then(|i| i.as_str()).or(x.as_str())).map(String::from),
                    _ => None,
                };
                let texto_id = s(q, "texto").map(|t| mapa_textos.get(&t).cloned().unwrap_or(t));
                let ano = q.get("ano").or_else(|| e.get("ano")).and_then(|x| x.as_i64().or_else(|| x.as_str().and_then(|s| s.parse().ok())));
                let b0 = q.get("b0").or_else(|| e.get("b0")).and_then(|x| x.as_f64());
                let desat = e.get("desat").or_else(|| q.get("desatualizada")).filter(|x| !x.is_null()).map(|x| x.to_string());
                let anulada = q.get("anulada").and_then(|x| x.as_bool()).unwrap_or(false);
                let hash = hash_questao(&enunciado, alternativas.as_ref());
                let mut extra = Map::new();
                for k in ["rubrica", "espelho", "max", "linhas", "proposta", "tags", "habilidade", "armadilha", "distratores", "normas", "edital_item"] {
                    if let Some(x) = q.get(k) {
                        extra.insert(k.into(), x.clone());
                    }
                }
                if let Some(x) = e.get("qualidade") {
                    extra.insert("qualidade".into(), x.clone());
                }
                let existe: bool = tx.query_row("SELECT 1 FROM questoes WHERE id = ?1", [&id], |_| Ok(())).optional()?.is_some();
                tx.execute(
                    "INSERT INTO questoes (id, concurso, disciplina, assunto, taxon, tipo, enunciado, alternativas, correta,
                        comentario, base, texto_id, origem, autor, banca, ano, orgao, cargo, prova, dificuldade, b0,
                        anulada, desatualizada, hash, dup_de, pacote, extra, criado)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?26,?27,?28)
                     ON CONFLICT(id) DO UPDATE SET concurso=excluded.concurso, disciplina=excluded.disciplina, assunto=excluded.assunto,
                        taxon=excluded.taxon, tipo=excluded.tipo, enunciado=excluded.enunciado, alternativas=excluded.alternativas,
                        correta=excluded.correta, comentario=excluded.comentario, base=excluded.base, texto_id=excluded.texto_id,
                        origem=excluded.origem, autor=excluded.autor, banca=excluded.banca, ano=excluded.ano, orgao=excluded.orgao,
                        cargo=excluded.cargo, prova=excluded.prova, dificuldade=excluded.dificuldade, b0=excluded.b0,
                        anulada=excluded.anulada, desatualizada=excluded.desatualizada, hash=excluded.hash, dup_de=excluded.dup_de,
                        pacote=excluded.pacote, extra=excluded.extra, suspensa=0",
                    params![
                        id,
                        concurso,
                        s(q, "disciplina"),
                        s(q, "assunto"),
                        taxon,
                        tipo,
                        enunciado,
                        alternativas.map(|a| a.to_string()),
                        s(q, "correta"),
                        s(q, "comentario"),
                        s(q, "base"),
                        texto_id,
                        origem,
                        s(&e, "autor").or_else(|| s(q, "autor")),
                        s(q, "banca").or_else(|| s(&e, "banca")),
                        ano,
                        s(q, "orgao").or_else(|| s(&e, "orgao")),
                        s(q, "cargo").or_else(|| s(&e, "cargo")),
                        s(q, "prova").or_else(|| s(&e, "prova_nome")).or_else(|| s(&e, "prova")),
                        s(q, "dificuldade"),
                        b0,
                        anulada as i32,
                        desat,
                        hash,
                        s(&e, "dup_de"),
                        pacote,
                        if extra.is_empty() { None } else { Some(Value::Object(extra).to_string()) },
                        agora()
                    ],
                )?;
                if existe {
                    // questão corrigida e reimportada: reportes abertos ficam resolvidos
                    tx.execute("UPDATE reportes SET estado = 'resolvido' WHERE questao = ?1 AND estado = 'aberto'", [&id])?;
                    rel.questoes_atualizadas += 1;
                } else {
                    rel.questoes_novas += 1;
                }
                let numero = q.get("numero").and_then(|x| x.as_i64()).unwrap_or(i as i64 + 1);
                itens_prova.push((numero, id));
            }
        }
        // caderno de prova (simulado fixo)
        // formato do Órbita: sem "tipo", é prova, a não ser que o id comece com "banco-"
        let tipo_pac = s(v, "tipo").unwrap_or_else(|| {
            if v.get("summa").is_none() && !pacote.starts_with("banco-") { "prova".into() } else { String::new() }
        });
        if tipo_pac == "prova" && !itens_prova.is_empty() {
            tx.execute(
                "INSERT INTO provas (id, concurso, titulo, descricao, tipo, duracao_min, ordem, pacote) VALUES (?1,?2,?3,?4,'prova',?5,?6,?7)
                 ON CONFLICT(id) DO UPDATE SET concurso=excluded.concurso, titulo=excluded.titulo, descricao=excluded.descricao,
                 duracao_min=excluded.duracao_min, ordem=excluded.ordem",
                params![
                    pacote,
                    concurso_pac,
                    s(v, "titulo").unwrap_or_else(|| pacote.clone()),
                    s(v, "descricao"),
                    v.get("duracao_min").and_then(|x| x.as_f64()),
                    v.get("ordem").and_then(|x| x.as_i64()),
                    pacote
                ],
            )?;
            tx.execute("DELETE FROM prova_itens WHERE prova = ?1", [&pacote])?;
            itens_prova.sort_by_key(|x| x.0);
            for (k, (_, q)) in itens_prova.iter().enumerate() {
                tx.execute("INSERT OR REPLACE INTO prova_itens (prova, numero, questao) VALUES (?1, ?2, ?3)", params![pacote, k as i64 + 1, q])?;
            }
            rel.provas += 1;
        }
        // provas declaradas explicitamente no pacote Summa
        if let Some(Value::Array(ps)) = v.get("provas") {
            for p in ps {
                let Some(pid) = s(p, "id") else { continue };
                let ids: Vec<String> = p.get("questoes").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                tx.execute(
                    "INSERT INTO provas (id, concurso, titulo, descricao, tipo, duracao_min, ordem, pacote) VALUES (?1,?2,?3,?4,'prova',?5,?6,?7)
                     ON CONFLICT(id) DO UPDATE SET concurso=excluded.concurso, titulo=excluded.titulo, descricao=excluded.descricao, duracao_min=excluded.duracao_min",
                    params![pid, s(p, "concurso").or_else(|| concurso_pac.clone()), s(p, "titulo").unwrap_or_else(|| pid.clone()), s(p, "descricao"),
                        p.get("duracao_min").and_then(|x| x.as_f64()), p.get("ordem").and_then(|x| x.as_i64()), pacote],
                )?;
                tx.execute("DELETE FROM prova_itens WHERE prova = ?1", [&pid])?;
                for (k, q) in ids.iter().enumerate() {
                    tx.execute("INSERT INTO prova_itens (prova, numero, questao) VALUES (?1, ?2, ?3)", params![pid, k as i64 + 1, q])?;
                }
                rel.provas += 1;
            }
        }
        tx.commit()?;
        self.limpar_cache();
        Ok(rel)
    }

    /// Dificuldade classificada pela IA com protocolo (D-046):
    /// `{"summa": 1, "tipo": "dificuldades", "protocolo": "ancoras-1", "autor": "<quem classificou>",
    ///   "itens": [{"questao": "<id>", "nivel": 1..5, "porque": "passos, conteúdo, armadilha"}]}`.
    /// A mesma IA (autor) classificando de novo a mesma questão substitui a classificação dela;
    /// IAs diferentes somam (o Summa usa a média dos níveis).
    pub fn importar_dificuldades(&mut self, v: &Value) -> Result<Relatorio> {
        let protocolo = s(v, "protocolo").ok_or_else(|| anyhow!("pacote de dificuldades sem \"protocolo\" (use \"{PROTOCOLO_DIFICULDADE}\")"))?;
        if protocolo != PROTOCOLO_DIFICULDADE {
            bail!("protocolo de dificuldade desconhecido: \"{protocolo}\" (este programa conhece \"{PROTOCOLO_DIFICULDADE}\")");
        }
        let autor = s(v, "autor").filter(|a| !a.trim().is_empty()).ok_or_else(|| anyhow!("pacote de dificuldades sem \"autor\" (quem classificou, ex.: \"claude-opus-5-5\")"))?;
        let itens = v.get("itens").and_then(|x| x.as_array()).ok_or_else(|| anyhow!("pacote de dificuldades sem a lista \"itens\""))?;
        let mut rel = Relatorio::default();
        let t = agora();
        let tx = self.c.transaction()?;
        for (i, it) in itens.iter().enumerate() {
            let Some(q) = s(it, "questao") else {
                rel.erros.push(format!("item {}: sem \"questao\"", i + 1));
                continue;
            };
            let nivel = it.get("nivel").and_then(|x| x.as_f64());
            let Some(nivel) = nivel.filter(|n| n.fract() == 0.0 && (1.0..=5.0).contains(n)) else {
                rel.erros.push(format!("{q}: \"nivel\" tem de ser um inteiro de 1 a 5"));
                continue;
            };
            let existe: bool = tx.query_row("SELECT 1 FROM questoes WHERE id = ?1", [&q], |_| Ok(())).optional()?.is_some();
            if !existe {
                rel.erros.push(format!("{q}: questão não existe no banco"));
                continue;
            }
            tx.execute(
                "INSERT INTO dificuldades (questao, autor, nivel, protocolo, porque, t) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(questao, autor) DO UPDATE SET nivel = excluded.nivel, protocolo = excluded.protocolo,
                    porque = excluded.porque, t = excluded.t",
                params![q, autor, nivel as i64, protocolo, s(it, "porque"), t],
            )?;
            rel.dificuldades += 1;
        }
        tx.commit()?;
        self.limpar_cache();
        Ok(rel)
    }

    /// Correção estruturada devolvida pela IA (discursiva ou redação).
    pub fn importar_correcao(&mut self, v: &Value) -> Result<Relatorio> {
        let resposta = v.get("resposta").and_then(|x| x.as_i64());
        let questao = s(v, "questao");
        let nota = v.get("nota").and_then(|x| x.as_f64()).ok_or_else(|| anyhow!("correção sem nota"))?;
        let max = v.get("max").and_then(|x| x.as_f64()).unwrap_or(10.0).max(1e-9);
        let (usuario, questao) = match resposta {
            Some(rid) => {
                let (u, q): (i64, String) = self
                    .c
                    .query_row("SELECT usuario, questao FROM respostas WHERE id = ?1", [rid], |r| Ok((r.get(0)?, r.get(1)?)))
                    .optional()?
                    .ok_or_else(|| anyhow!("resposta {rid} não existe"))?;
                (u, q)
            }
            None => {
                let u = v.get("usuario").and_then(|x| x.as_i64()).ok_or_else(|| anyhow!("correção sem 'resposta' nem 'usuario'"))?;
                (u, questao.ok_or_else(|| anyhow!("correção sem questão"))?)
            }
        };
        self.c.execute(
            "INSERT INTO correcoes (usuario, resposta, questao, nota, max, dados, t) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![usuario, resposta, questao, nota, max, v.to_string(), agora()],
        )?;
        if let Some(rid) = resposta {
            self.c.execute("UPDATE respostas SET y = ?1 WHERE id = ?2", params![(nota / max).clamp(0.0, 1.0), rid])?;
        }
        Ok(Relatorio { correcoes: 1, ..Default::default() })
    }

    /// Importa o banco inteiro do site Órbita (`site/dados`), com a camada científica
    /// (`meta/questoes.json`: taxonomia, dificuldade a priori, origem, textos extraídos),
    /// a taxonomia canônica e as imagens (copiadas para `midia/orbita/`).
    pub fn importar_orbita(&mut self, dados: &Path, pasta_atleta: &Path) -> Result<Relatorio> {
        let mut rel = Relatorio::default();
        let ler = |p: &Path| -> Result<Value> { Ok(serde_json::from_str(fs::read_to_string(p)?.trim_start_matches('\u{feff}'))?) };
        // 1. taxonomia
        let tax = dados.join("taxonomia").join("taxonomia.json");
        if tax.exists() {
            let v = ler(&tax)?;
            if let Some(Value::Array(nos)) = v.get("nos") {
                let tx = self.c.transaction()?;
                for n in nos {
                    tx.execute(
                        "INSERT OR REPLACE INTO taxon (id, pai, nome, nivel) VALUES (?1, ?2, ?3, ?4)",
                        params![s(n, "id"), s(n, "pai"), s(n, "nome").unwrap_or_default(), n.get("nivel").and_then(|x| x.as_i64()).unwrap_or(0)],
                    )?;
                    rel.taxon += 1;
                }
                tx.commit()?;
            }
        }
        // 2. specs
        if let Ok(rd) = fs::read_dir(dados.join("concursos")) {
            for e in rd.flatten() {
                if e.path().extension().map_or(false, |x| x == "json") {
                    match ler(&e.path()).and_then(|v| self.importar_spec(&v)) {
                        Ok(r) => rel.somar(r),
                        Err(err) => rel.erros.push(format!("{}: {err}", e.path().display())),
                    }
                }
            }
        }
        // 3. camada científica
        let mut enr: Enriquecimento = HashMap::new();
        let meta = dados.join("meta").join("questoes.json");
        if meta.exists() {
            if let Value::Object(m) = ler(&meta)? {
                enr = m.into_iter().collect();
            }
        }
        let mut textos_enr: HashMap<String, Value> = HashMap::new();
        let mt = dados.join("meta").join("textos.json");
        if mt.exists() {
            if let Value::Object(m) = ler(&mt)? {
                textos_enr = m.into_iter().collect();
            }
        }
        // 4. cadernos e bancos (todas as pastas simulados*)
        let mut arquivos = Vec::new();
        for e in fs::read_dir(dados)?.flatten() {
            let p = e.path();
            if p.is_dir() && p.file_name().map_or(false, |n| n.to_string_lossy().starts_with("simulados")) {
                for f in fs::read_dir(&p)?.flatten() {
                    if f.path().extension().map_or(false, |x| x == "json") {
                        arquivos.push(f.path());
                    }
                }
            }
        }
        arquivos.sort();
        // bancos primeiro, provas depois (provas podem referenciar itens dos bancos)
        arquivos.sort_by_key(|p| fs::read_to_string(p).map(|t| t.contains("\"tipo\": \"prova\"") || t.contains("\"tipo\":\"prova\"")).unwrap_or(false));
        for p in &arquivos {
            let r = ler(p).and_then(|v| {
                if v.get("teste").and_then(|x| x.as_bool()) == Some(true) {
                    return Ok(Relatorio::default());
                }
                let nome = p.file_stem().unwrap().to_string_lossy().to_string();
                // regra do formato do Órbita (FORMATO.md): sem "concurso", o padrão é tp26-adm
                let mut v = v;
                if v.get("questoes").is_some() && v.get("concurso").is_none() {
                    v["concurso"] = json!("tp26-adm");
                }
                self.importar_valor(&v, &nome, &enr, &textos_enr)
            });
            match r {
                Ok(r) => rel.somar(r),
                Err(err) => rel.erros.push(format!("{}: {err}", p.display())),
            }
        }
        // 5. imagens: /assets/questoes/... -> midia/orbita/...
        let assets = dados.parent().map(|s| s.join("assets").join("questoes"));
        if let Some(a) = assets.filter(|a| a.exists()) {
            let destino = pasta_atleta.join("midia").join("orbita");
            rel.midias += copiar_arvore(&a, &destino)?;
            self.c.execute_batch(
                "UPDATE questoes SET enunciado = REPLACE(enunciado, '[[img:/assets/questoes/', '[[img:midia/orbita/') WHERE enunciado LIKE '%[[img:/assets/questoes/%';
                 UPDATE textos SET conteudo = REPLACE(conteudo, '[[img:/assets/questoes/', '[[img:midia/orbita/') WHERE conteudo LIKE '%[[img:/assets/questoes/%';",
            )?;
        }
        self.limpar_cache();
        self.c.execute(
            "INSERT INTO importacoes (arquivo, hash, t, resumo) VALUES (?1, NULL, ?2, ?3)",
            params![format!("orbita:{}", dados.display()), agora(), rel.resumo()],
        )?;
        Ok(rel)
    }

    /// Processa a pasta `entrada/`: importa cada .json e move para `importados/` ou `com-erro/`.
    pub fn processar_entrada(&mut self, pasta_atleta: &Path) -> Result<Vec<(String, Result<Relatorio, String>)>> {
        let entrada = pasta_atleta.join("entrada");
        let mut out = Vec::new();
        let Ok(rd) = fs::read_dir(&entrada) else { return Ok(out) };
        let mut arqs: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.is_file() && p.extension().map_or(false, |x| x == "json")).collect();
        arqs.sort();
        for p in arqs {
            let nome = p.file_name().unwrap().to_string_lossy().to_string();
            let carimbo = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
            match self.importar_arquivo(&p) {
                Ok(r) => {
                    let dest = entrada.join("importados").join(format!("{carimbo}-{nome}"));
                    let _ = fs::create_dir_all(entrada.join("importados"));
                    let _ = fs::rename(&p, &dest);
                    out.push((nome, Ok(r)));
                }
                Err(e) => {
                    let _ = fs::create_dir_all(entrada.join("com-erro"));
                    let dest = entrada.join("com-erro").join(format!("{carimbo}-{nome}"));
                    let _ = fs::rename(&p, &dest);
                    let _ = fs::write(dest.with_extension("erro.txt"), format!("{e:#}"));
                    out.push((nome, Err(format!("{e:#}"))));
                }
            }
        }
        Ok(out)
    }
}

fn copiar_arvore(de: &Path, para: &Path) -> Result<u32> {
    let mut n = 0;
    fs::create_dir_all(para)?;
    for e in fs::read_dir(de)?.flatten() {
        let p = e.path();
        let alvo = para.join(e.file_name());
        if p.is_dir() {
            n += copiar_arvore(&p, &alvo)?;
        } else if !alvo.exists() || fs::metadata(&alvo)?.len() != fs::metadata(&p)?.len() {
            fs::copy(&p, &alvo)?;
            n += 1;
        }
    }
    Ok(n)
}

pub fn agora() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Esqueleto de exemplo de pacote (para `summa esquema`).
pub fn exemplo_pacote() -> Value {
    json!({
        "summa": 1,
        "tipo": "pacote",
        "id": "tp26-ia-crase-2026-11-29",
        "concurso": "tp26-adm",
        "textos": [{"id": "t1", "titulo": "Texto-base", "conteudo": "Parágrafo 1...\n\nParágrafo 2...", "fonte": "Texto inédito"}],
        "questoes": [{
            "id": "tp26-ia-crase-001",
            "tipo": "me",
            "disciplina": "lp",
            "assunto": "lp-crase",
            "taxon": "lp.sintaxe.crase",
            "texto": "t1",
            "enunciado": "Assinale a alternativa em que o acento grave está empregado corretamente.",
            "alternativas": {"A": "...", "B": "...", "C": "...", "D": "...", "E": "..."},
            "correta": "C",
            "comentario": "Por que C; por que o distrator mais tentador engana; a regra.",
            "base": "Regência do verbo 'referir-se'",
            "origem": "ia",
            "banca": "Cesgranrio",
            "dificuldade": "dificil"
        }],
        "provas": [{"id": "tp26-ia-sim-07", "titulo": "Simulado inédito 07", "duracao_min": 240, "questoes": ["tp26-ia-crase-001"]}]
    })
}
