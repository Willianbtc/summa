//! BLOCOS DE FOCO (D-053): o relógio do estudo, com cada pausa contada.
//!
//! Um bloco é um Pomodoro (tempo planejado) ou um bloco livre (o relógio sobe e o atleta para
//! quando quiser). Ele guarda o começo, o fim, cada pausa com o motivo que o atleta declarou
//! (louça, rua, me chamaram…), as distrações que ele mesmo marcou, a disciplina, a intenção e
//! a nota que ele deu ao próprio foco. Respiração e meditação também viram blocos (de uma vez,
//! no fim), para entrarem nas estatísticas da calma.
//!
//! Tempo de foco = do começo ao fim, menos as pausas. O app manda um pulso a cada 30 s
//! (`visto`): se ele fechar com um bloco aberto, o bloco é fechado no último pulso, e não no
//! instante em que o app volta (as horas em que o app ficou fechado não viram estudo).
//!
//! Cada bloco de estudo planta uma árvore no bosque: a espécie vem da disciplina, o tamanho dos
//! minutos de foco, e quem desiste no meio planta uma árvore seca.

use crate::banco::Banco;
use crate::importar::agora;
use anyhow::{anyhow, bail, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Sem pulso há mais que isto, o app fechou com o bloco aberto.
pub const PULSO_VELHO_MS: i64 = 3 * 60_000;
/// Tipos de bloco que contam como estudo (os outros são a calma: respiração e meditação).
pub const TIPOS_ESTUDO: [&str; 2] = ["pomodoro", "livre"];
/// Espécies do bosque, na ordem das disciplinas do edital (a 8ª disciplina volta ao ipê-amarelo).
pub const ESPECIES: [&str; 7] = ["ipe-amarelo", "ipe-roxo", "araucaria", "jacaranda", "pau-brasil", "embauba", "paineira"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Pausa {
    pub ini: i64,
    pub fim: Option<i64>,
    pub motivo: String,
}

#[derive(Debug, Clone)]
pub struct Bloco {
    pub id: i64,
    pub usuario: i64,
    pub tipo: String,
    pub inicio: i64,
    pub fim: Option<i64>,
    pub visto: i64,
    pub planejado_ms: Option<i64>,
    pub foco_ms: i64,
    pub estado: String,
    pub concurso: Option<String>,
    pub disciplina: Option<String>,
    pub intencao: Option<String>,
    pub nota: Option<i64>,
    pub distracoes: i64,
    pub pausas: Vec<Pausa>,
    pub extra: Value,
}

impl Bloco {
    pub fn estudo(&self) -> bool {
        TIPOS_ESTUDO.contains(&self.tipo.as_str())
    }
    pub fn aberto(&self) -> bool {
        self.estado == "aberto"
    }
    pub fn pausado(&self) -> bool {
        self.pausas.last().map_or(false, |p| p.fim.is_none())
    }
    /// Milissegundos em pausa até `ate`.
    pub fn pausado_ms(&self, ate: i64) -> i64 {
        self.pausas.iter().map(|p| (p.fim.unwrap_or(ate).min(ate) - p.ini).max(0)).sum()
    }
    /// Milissegundos de foco até `ate` (para bloco fechado, `ate` = fim).
    pub fn foco_ate(&self, ate: i64) -> i64 {
        let ate = self.fim.map_or(ate, |f| f.min(ate));
        ((ate - self.inicio).max(0) - self.pausado_ms(ate)).max(0)
    }
    /// Os trechos de foco de verdade: [início, fim) menos as pausas.
    pub fn trechos(&self, agora: i64) -> Vec<(i64, i64)> {
        let fim = self.fim.unwrap_or(agora);
        let pausas: Vec<(i64, i64)> = self.pausas.iter().map(|p| (p.ini, p.fim.unwrap_or(fim).min(fim))).collect();
        summa_motor::rotina::subtrair(&[(self.inicio, fim)], &summa_motor::rotina::unir(&pausas))
    }
    /// A árvore do bloco (só blocos de estudo).
    pub fn arvore(&self, agora: i64) -> Value {
        if !self.estudo() {
            return Value::Null;
        }
        let min = self.foco_ate(agora) as f64 / 60_000.0;
        let especie = self.extra.get("especie").and_then(|x| x.as_str()).unwrap_or(ESPECIES[0]);
        json!({"especie": especie, "tamanho": summa_motor::rotina::tamanho_arvore(min), "seca": self.estado == "abandonado",
               "crescendo": self.aberto(), "semente": self.id})
    }
    pub fn json(&self, agora: i64) -> Value {
        json!({
            "id": self.id, "tipo": self.tipo, "inicio": self.inicio, "fim": self.fim, "visto": self.visto,
            "planejado_ms": self.planejado_ms, "foco_ms": if self.aberto() { self.foco_ate(agora) } else { self.foco_ms },
            "pausado_ms": self.pausado_ms(self.fim.unwrap_or(agora)), "pausado": self.pausado(),
            "estado": self.estado, "concurso": self.concurso, "disciplina": self.disciplina, "intencao": self.intencao,
            "nota": self.nota, "distracoes": self.distracoes, "pausas": self.pausas, "extra": self.extra,
            "arvore": self.arvore(agora), "agora": agora,
        })
    }
}

/// Opções de um bloco novo.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct NovoBloco {
    pub tipo: String,
    pub planejado_min: Option<f64>,
    pub concurso: Option<String>,
    pub disciplina: Option<String>,
    pub intencao: Option<String>,
    #[serde(default)]
    pub extra: Value,
}

const COLUNAS: &str = "id, usuario, tipo, inicio, fim, visto, planejado_ms, foco_ms, estado, concurso, disciplina, intencao, nota, distracoes, pausas, extra";

fn de_linha(r: &rusqlite::Row) -> rusqlite::Result<Bloco> {
    let pausas: Option<String> = r.get(14)?;
    let extra: Option<String> = r.get(15)?;
    Ok(Bloco {
        id: r.get(0)?,
        usuario: r.get(1)?,
        tipo: r.get(2)?,
        inicio: r.get(3)?,
        fim: r.get(4)?,
        visto: r.get(5)?,
        planejado_ms: r.get(6)?,
        foco_ms: r.get(7)?,
        estado: r.get(8)?,
        concurso: r.get(9)?,
        disciplina: r.get(10)?,
        intencao: r.get(11)?,
        nota: r.get(12)?,
        distracoes: r.get(13)?,
        pausas: pausas.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
        extra: extra.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| json!({})),
    })
}

fn limpa(s: Option<String>, max: usize) -> Option<String> {
    s.map(|x| x.trim().chars().take(max).collect::<String>()).filter(|x| !x.is_empty())
}

impl Banco {
    pub fn foco_bloco(&self, id: i64) -> Result<Bloco> {
        self.c
            .query_row(&format!("SELECT {COLUNAS} FROM foco_blocos WHERE id = ?1"), [id], de_linha)
            .map_err(|_| anyhow!("bloco de foco {id} não existe"))
    }

    fn foco_gravar(&self, b: &Bloco) -> Result<()> {
        self.c.execute(
            "UPDATE foco_blocos SET fim = ?1, visto = ?2, planejado_ms = ?3, foco_ms = ?4, estado = ?5, nota = ?6, distracoes = ?7,
             pausas = ?8, extra = ?9, disciplina = ?10, intencao = ?11 WHERE id = ?12",
            params![b.fim, b.visto, b.planejado_ms, b.foco_ms, b.estado, b.nota, b.distracoes,
                    serde_json::to_string(&b.pausas)?, b.extra.to_string(), b.disciplina, b.intencao, b.id],
        )?;
        Ok(())
    }

    /// Blocos do usuário que tocam a janela [ini, fim] (em ordem de início).
    pub fn foco_blocos(&self, usuario: i64, ini: i64, fim: i64) -> Result<Vec<Bloco>> {
        let mut st = self.c.prepare(&format!(
            "SELECT {COLUNAS} FROM foco_blocos WHERE usuario = ?1 AND inicio <= ?3 AND COALESCE(fim, visto) >= ?2 ORDER BY inicio, id"
        ))?;
        let v = st.query_map(params![usuario, ini, fim], de_linha)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// Fecha um bloco aberto. `quando` = o instante do fim (o último pulso, se o app fechou).
    fn foco_fechar(&self, b: &mut Bloco, quando: i64, estado: &str) -> Result<()> {
        let quando = quando.max(b.inicio);
        for p in b.pausas.iter_mut() {
            if p.fim.is_none() {
                p.fim = Some(quando.max(p.ini));
            }
        }
        b.fim = Some(quando);
        b.visto = b.visto.max(quando);
        b.foco_ms = b.foco_ate(quando);
        b.estado = estado.to_string();
        self.foco_gravar(b)
    }

    /// O bloco aberto do usuário. Se o app ficou fechado (sem pulso há mais de 3 min), o bloco
    /// é fechado no último pulso como "interrompido" e volta em `fechado`.
    pub fn foco_aberto(&self, usuario: i64) -> Result<Value> {
        let t = agora();
        let aberto: Option<Bloco> = self
            .c
            .query_row(&format!("SELECT {COLUNAS} FROM foco_blocos WHERE usuario = ?1 AND estado = 'aberto' ORDER BY inicio DESC LIMIT 1"), [usuario], de_linha)
            .ok();
        let Some(mut b) = aberto else { return Ok(json!({"aberto": null})) };
        if t - b.visto > PULSO_VELHO_MS {
            b.extra["fechado_sozinho"] = json!(true);
            let quando = b.visto;
            self.foco_fechar(&mut b, quando, "interrompido")?;
            return Ok(json!({"aberto": null, "fechado": b.json(t)}));
        }
        Ok(json!({"aberto": b.json(t)}))
    }

    /// Começa um bloco. Um bloco que ainda estivesse aberto é fechado agora (interrompido).
    pub fn foco_comecar(&self, usuario: i64, n: NovoBloco) -> Result<Value> {
        let t = agora();
        let tipo = n.tipo.trim().to_string();
        if !["pomodoro", "livre", "respiracao", "meditacao"].contains(&tipo.as_str()) {
            bail!("tipo de bloco desconhecido: {tipo}");
        }
        let abertos = {
            let mut st = self.c.prepare(&format!("SELECT {COLUNAS} FROM foco_blocos WHERE usuario = ?1 AND estado = 'aberto'"))?;
            let v = st.query_map([usuario], de_linha)?.collect::<rusqlite::Result<Vec<_>>>()?;
            v
        };
        for mut b in abertos {
            let quando = if t - b.visto > PULSO_VELHO_MS { b.visto } else { t };
            self.foco_fechar(&mut b, quando, "interrompido")?;
        }
        let mut extra = if n.extra.is_object() { n.extra.clone() } else { json!({}) };
        let disciplina = limpa(n.disciplina, 80);
        // espécie da árvore: a posição da disciplina no edital (ipê-amarelo se não houver)
        if TIPOS_ESTUDO.contains(&tipo.as_str()) && extra.get("especie").is_none() {
            let mut k = 0usize;
            if let (Some(c), Some(d)) = (n.concurso.as_deref(), disciplina.as_deref()) {
                if let Ok(cc) = self.concurso(c) {
                    if let Some(i) = cc.disc.iter().position(|x| x.id == d || x.nome == d) {
                        k = i % ESPECIES.len();
                    }
                }
            }
            extra["especie"] = json!(ESPECIES[k]);
        }
        let planejado = n.planejado_min.filter(|m| *m > 0.0).map(|m| (m * 60_000.0).round() as i64);
        self.c.execute(
            "INSERT INTO foco_blocos (usuario, tipo, inicio, visto, planejado_ms, estado, concurso, disciplina, intencao, pausas, extra)
             VALUES (?1,?2,?3,?3,?4,'aberto',?5,?6,?7,'[]',?8)",
            params![usuario, tipo, t, planejado, limpa(n.concurso, 80), disciplina, limpa(n.intencao, 200), extra.to_string()],
        )?;
        let id = self.c.last_insert_rowid();
        Ok(self.foco_bloco(id)?.json(t))
    }

    fn foco_aberto_por_id(&self, id: i64) -> Result<Bloco> {
        let b = self.foco_bloco(id)?;
        if !b.aberto() {
            bail!("este bloco já terminou");
        }
        Ok(b)
    }

    /// Pausa honesta: o motivo fica registrado e o tempo parado não conta como foco. Já
    /// pausado, só troca o motivo da pausa aberta (a pausa começa no clique; o motivo vem depois).
    pub fn foco_pausar(&self, id: i64, motivo: &str) -> Result<Value> {
        let t = agora();
        let mut b = self.foco_aberto_por_id(id)?;
        let motivo = motivo.trim().chars().take(60).collect::<String>();
        let motivo = if motivo.is_empty() { "outro".to_string() } else { motivo };
        if b.pausado() {
            if let Some(p) = b.pausas.last_mut() {
                p.motivo = motivo;
            }
        } else {
            b.pausas.push(Pausa { ini: t, fim: None, motivo });
        }
        b.visto = t;
        self.foco_gravar(&b)?;
        Ok(b.json(t))
    }

    pub fn foco_retomar(&self, id: i64) -> Result<Value> {
        let t = agora();
        let mut b = self.foco_aberto_por_id(id)?;
        if let Some(p) = b.pausas.last_mut() {
            if p.fim.is_none() {
                p.fim = Some(t);
            }
        }
        b.visto = t;
        self.foco_gravar(&b)?;
        Ok(b.json(t))
    }

    /// "Me distraí": a mente saiu do estudo sem eu sair da cadeira (o celular, um pensamento).
    pub fn foco_distracao(&self, id: i64) -> Result<Value> {
        let t = agora();
        let mut b = self.foco_aberto_por_id(id)?;
        b.distracoes += 1;
        b.visto = t;
        self.foco_gravar(&b)?;
        Ok(b.json(t))
    }

    /// Mais `min` minutos no tempo planejado do Pomodoro.
    pub fn foco_estender(&self, id: i64, min: f64) -> Result<Value> {
        let t = agora();
        let mut b = self.foco_aberto_por_id(id)?;
        let add = (min.clamp(1.0, 120.0) * 60_000.0).round() as i64;
        b.planejado_ms = Some(b.planejado_ms.unwrap_or_else(|| b.foco_ate(t)) + add);
        b.extra["estendido_min"] = json!(b.extra.get("estendido_min").and_then(|x| x.as_f64()).unwrap_or(0.0) + min.clamp(1.0, 120.0));
        b.visto = t;
        self.foco_gravar(&b)?;
        Ok(b.json(t))
    }

    /// Sinal de vida do app (a cada ~30 s).
    pub fn foco_pulso(&self, id: i64) -> Result<Value> {
        let t = agora();
        self.c.execute("UPDATE foco_blocos SET visto = ?1 WHERE id = ?2 AND estado = 'aberto'", params![t, id])?;
        Ok(json!({"ok": true, "agora": t}))
    }

    /// Termina o bloco: `concluido` (cumpriu o plano ou, no livre, parou quando quis),
    /// `interrompido` (parou antes do plano e guardou o tempo) ou `abandonado` (desistiu: a
    /// árvore seca; o tempo de foco que houve continua sendo tempo de estudo).
    pub fn foco_terminar(&self, id: i64, estado: &str, nota: Option<i64>, anotacao: Option<&str>) -> Result<Value> {
        let t = agora();
        let mut b = self.foco_bloco(id)?;
        if !["concluido", "interrompido", "abandonado"].contains(&estado) {
            bail!("estado de fim desconhecido: {estado}");
        }
        if b.aberto() {
            self.foco_fechar(&mut b, t, estado)?;
        }
        self.foco_avaliar_bloco(&mut b, nota, anotacao)?;
        Ok(b.json(t))
    }

    fn foco_avaliar_bloco(&self, b: &mut Bloco, nota: Option<i64>, anotacao: Option<&str>) -> Result<()> {
        if let Some(n) = nota {
            b.nota = Some(n.clamp(1, 5));
        }
        if let Some(a) = anotacao.map(|x| x.trim()).filter(|x| !x.is_empty()) {
            b.extra["anotacao"] = json!(a.chars().take(500).collect::<String>());
        }
        self.foco_gravar(b)
    }

    /// Nota do foco (1 a 5) e anotação depois que o bloco acabou (no intervalo, por exemplo).
    pub fn foco_avaliar(&self, id: i64, nota: Option<i64>, anotacao: Option<&str>) -> Result<Value> {
        let mut b = self.foco_bloco(id)?;
        self.foco_avaliar_bloco(&mut b, nota, anotacao)?;
        Ok(b.json(agora()))
    }

    /// Bloco de uma vez (respiração, meditação, ou um Pomodoro registrado no fim): termina agora
    /// e começou `ms` antes.
    pub fn foco_registrar(&self, usuario: i64, tipo: &str, ms: i64, extra: Value) -> Result<Value> {
        let t = agora();
        let ms = ms.clamp(0, 12 * 3_600_000);
        let extra = if extra.is_object() { extra } else { json!({}) };
        self.c.execute(
            "INSERT INTO foco_blocos (usuario, tipo, inicio, fim, visto, foco_ms, estado, pausas, extra) VALUES (?1,?2,?3,?4,?4,?5,'concluido','[]',?6)",
            params![usuario, tipo, t - ms, t, ms, extra.to_string()],
        )?;
        Ok(self.foco_bloco(self.c.last_insert_rowid())?.json(t))
    }

    /// Compatibilidade com a chamada antiga (`registrar_foco`, minutos no fim).
    pub fn registrar_foco(&self, usuario: i64, tipo: &str, minutos: f64) -> Result<()> {
        self.foco_registrar(usuario, tipo, (minutos * 60_000.0).round() as i64, json!({}))?;
        Ok(())
    }
}
