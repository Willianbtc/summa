//! API ÚNICA das telas: `despachar(estado, ação, argumentos) -> JSON`.
//!
//! O app de Windows (Tauri) e o servidor local de desenvolvimento (`summa servir`) chamam
//! esta mesma função. Toda tela fala com o Summa só por aqui: um lugar para ler, testar e
//! documentar.

use crate::banco::{Banco, Filtro};
use crate::importar::agora;
use crate::pasta;
use crate::prompts::ModoIa;
use crate::sessao::OpcoesSessao;
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::path::PathBuf;

pub struct Estado {
    pub banco: Option<Banco>,
}

impl Estado {
    /// Abre a pasta configurada, se houver.
    pub fn iniciar() -> Estado {
        let banco = pasta::pasta_configurada().and_then(|p| Banco::abrir(&p).ok());
        if let Some(b) = &banco {
            let _ = pasta::backup_diario(&b.pasta);
        }
        Estado { banco }
    }
    fn b(&mut self) -> Result<&mut Banco> {
        self.banco.as_mut().ok_or_else(|| anyhow!("escolha a pasta do atleta primeiro"))
    }
}

fn i(v: &Value, k: &str) -> Result<i64> {
    v.get(k).and_then(|x| x.as_i64().or_else(|| x.as_str().and_then(|s| s.parse().ok()))).ok_or_else(|| anyhow!("falta '{k}'"))
}
fn s<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v.get(k).and_then(|x| x.as_str()).ok_or_else(|| anyhow!("falta '{k}'"))
}
fn so<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(|x| x.as_str()).filter(|x| !x.is_empty())
}

pub fn despachar(e: &mut Estado, acao: &str, a: &Value) -> Result<Value> {
    match acao {
        "estado" => {
            let configurada = e.banco.as_ref().map(|b| b.pasta.to_string_lossy().to_string());
            let mut out = json!({
                "versao": env!("CARGO_PKG_VERSION"),
                "pasta": configurada,
                "pasta_padrao": pasta::pasta_padrao().to_string_lossy(),
            });
            if let Some(b) = &e.banco {
                out["usuarios"] = json!(b.listar_usuarios()?);
                out["concursos"] = json!(b.listar_concursos()?);
                out["estatisticas"] = b.estatisticas()?;
                out["plantada"] = json!(b.plantada);
            }
            Ok(out)
        }
        "escolher_pasta" => {
            let p = PathBuf::from(s(a, "pasta")?);
            let b = Banco::abrir(&p)?;
            pasta::lembrar_pasta(&p)?;
            e.banco = Some(b);
            despachar(e, "estado", &Value::Null)
        }
        "criar_usuario" => {
            let id = e.b()?.criar_usuario(s(a, "nome")?, so(a, "cor"))?;
            Ok(json!({"id": id}))
        }
        "renomear_usuario" => {
            e.b()?.renomear_usuario(i(a, "usuario")?, s(a, "nome")?, so(a, "cor"))?;
            Ok(json!({"ok": true}))
        }
        // D-040: que IA o atleta usa ("chat" = gratuita no navegador, "code" = Claude Code)
        "definir_ia" => {
            let u = i(a, "usuario")?;
            let modo = if ModoIa::de(so(a, "ia")) == ModoIa::Chat { "chat" } else { "code" };
            let b = e.b()?;
            let mut cfg = b.usuario(u)?.config;
            cfg["ia"] = json!(modo);
            b.salvar_config(u, &cfg)?;
            Ok(json!({"ia": modo}))
        }
        // D-043: questões da mesma banca de outros concursos entram nas escolhas automáticas?
        // D-063: a meta de questões de estudo por dia (null ou 0 = a da fase, decidida pelo Summa)
        "definir_meta" => {
            let u = i(a, "usuario")?;
            let n = a.get("meta").and_then(|x| x.as_u64()).filter(|&n| n > 0);
            if n.map_or(false, |n| n > 300) {
                bail!("meta grande demais: até 300 questões por dia");
            }
            let b = e.b()?;
            let mut cfg = b.usuario(u)?.config;
            cfg["meta_dia"] = json!(n);
            b.salvar_config(u, &cfg)?;
            Ok(json!({"meta_dia": n}))
        }
        // D-063: o próximo passo que o treinador decide (painel e fim de cada bloco)
        "proximo_passo" => e.b()?.proximo_passo(i(a, "usuario")?, s(a, "concurso")?),
        // D-063: as pendências (errou, deixou em branco ou chutou) até acertar com certeza
        "pendencias" => e.b()?.lista_pendencias(i(a, "usuario")?, so(a, "concurso")),
        "definir_pool_banca" => {
            let u = i(a, "usuario")?;
            let ligado = a.get("ligado").and_then(|x| x.as_bool()).unwrap_or(true);
            let b = e.b()?;
            let mut cfg = b.usuario(u)?.config;
            cfg["pool_banca"] = json!(ligado);
            b.salvar_config(u, &cfg)?;
            Ok(json!({"pool_banca": ligado}))
        }
        // D-039: o pacote inicial que vem no instalador
        "semente" => {
            let Some(sem) = crate::semente::semente_padrao() else { return Ok(json!({"disponivel": false})) };
            let mut v = crate::semente::resumo(&sem);
            v["disponivel"] = json!(true);
            v["faltando"] = e.b()?.semente_faltando(&sem)?;
            Ok(v)
        }
        "mesclar_semente" => {
            let sem = crate::semente::semente_padrao().ok_or_else(|| anyhow!("o pacote inicial não veio com esta instalação"))?;
            e.b()?.mesclar_semente(&sem)
        }
        "definir_concurso" => {
            e.b()?.definir_concurso_ativo(i(a, "usuario")?, s(a, "concurso")?)?;
            Ok(json!({"ok": true}))
        }
        "definir_data_prova" => {
            e.b()?.definir_data_prova(s(a, "concurso")?, so(a, "data"))?;
            Ok(json!({"ok": true}))
        }
        "spec" => e.b()?.spec_json(s(a, "concurso")?),
        "painel" => e.b()?.painel(i(a, "usuario")?, s(a, "concurso")?),
        "rating" => Ok(json!(e.b()?.rating(i(a, "usuario")?, s(a, "concurso")?, None)?)),
        "historico_rating" => Ok(json!(e.b()?.historico_rating(i(a, "usuario")?, s(a, "concurso")?)?)),
        "faixas" => Ok(json!(summa_motor::liga::significado_faixas(a.get("c").and_then(|x| x.as_f64()).unwrap_or(0.2)))),
        "provas" => Ok(json!(e.b()?.listar_provas(so(a, "concurso"), a.get("usuario").and_then(|x| x.as_i64()))?)),
        "iniciar_sessao" => {
            let o: OpcoesSessao = serde_json::from_value(a.get("opcoes").cloned().unwrap_or(json!({})))?;
            e.b()?.iniciar_sessao(i(a, "usuario")?, &o)
        }
        "sessao" => e.b()?.sessao(i(a, "sessao")?),
        "responder" => {
            let cz = a.get("certeza").and_then(|x| x.as_u64()).map(|x| x as u8);
            e.b()?.responder(i(a, "sessao")?, s(a, "questao")?, so(a, "resposta"), cz, a.get("ms").and_then(|x| x.as_i64()))
        }
        "avancar_avulsa" | "avancar" => e.b()?.avancar_avulsa(i(a, "sessao")?),
        // D-049: o que o tutor recomenda agora (assuntos, do que mais rende ao que menos rende)
        "tutor" => e.b()?.tutor(i(a, "usuario")?, s(a, "concurso")?, a.get("n").and_then(|x| x.as_u64()).unwrap_or(10) as usize),
        "finalizar" => e.b()?.finalizar(i(a, "sessao")?, a.get("redacao").and_then(|x| x.as_f64())),
        "descartar_sessao" => e.b()?.descartar_sessao(i(a, "sessao")?),
        "restaurar_sessao" => e.b()?.restaurar_sessao(i(a, "sessao")?),
        "descartar_historico" => e.b()?.descartar_historico(i(a, "usuario")?),
        // D-055: o peso do que se vai descartar (ou do que já está descartado) e a volta em lote
        "peso_das_partidas" => {
            let b = e.b()?;
            let ids: Vec<i64> = if let Some(sid) = a.get("sessao").and_then(|x| x.as_i64()) {
                vec![sid]
            } else if let Some(v) = a.get("sessoes").and_then(|x| x.as_array()) {
                v.iter().filter_map(|x| x.as_i64()).collect()
            } else {
                match so(a, "quais").unwrap_or("ativas") {
                    "descartadas" => b.descartadas_do_usuario(i(a, "usuario")?)?,
                    _ => b.ativas_do_usuario(i(a, "usuario")?)?,
                }
            };
            b.peso_das_partidas(&ids)
        }
        "restaurar_sessoes" => {
            let ids: Vec<i64> = a.get("sessoes").and_then(|x| x.as_array()).map(|v| v.iter().filter_map(|x| x.as_i64()).collect()).unwrap_or_default();
            if ids.is_empty() {
                bail!("falta 'sessoes'");
            }
            e.b()?.restaurar_sessoes(&ids)
        }
        // D-056: os concursos do banco vistos com a mesma medida do atleta
        "comparar_concursos" => e.b()?.comparar_concursos(i(a, "usuario")?),
        // D-034: "não li" (devolver), excluir de verdade, apagar usuário
        "devolver" => {
            let desfazer = a.get("desfazer").and_then(|x| x.as_bool()).unwrap_or(false);
            if let Some(sid) = a.get("sessao").and_then(|x| x.as_i64()) {
                e.b()?.devolver_sessao(sid, desfazer)
            } else {
                let ids: Vec<i64> = a.get("respostas").and_then(|x| x.as_array()).map(|v| v.iter().filter_map(|x| x.as_i64()).collect()).unwrap_or_default();
                if ids.is_empty() {
                    bail!("falta 'respostas' ou 'sessao'");
                }
                e.b()?.devolver(&ids, desfazer)
            }
        }
        "vistas_ao_excluir" => {
            let b = e.b()?;
            let ids = match a.get("sessao").and_then(|x| x.as_i64()) {
                Some(sid) => vec![sid],
                None => b.descartadas_do_usuario(i(a, "usuario")?)?,
            };
            Ok(json!({"partidas": ids.len(), "vistas": b.vistas_das_partidas(&ids)?}))
        }
        "excluir_sessao" => {
            let dev = a.get("devolver").and_then(|x| x.as_bool()).unwrap_or(false);
            e.b()?.excluir_sessao(i(a, "sessao")?, dev)
        }
        "excluir_descartadas" => {
            let dev = a.get("devolver").and_then(|x| x.as_bool()).unwrap_or(false);
            e.b()?.excluir_descartadas(i(a, "usuario")?, dev)
        }
        "apagar_usuario" => {
            let b = e.b()?;
            let u = i(a, "usuario")?;
            // confirmação digitada: o nome exato do usuário
            let nome = b.usuario(u)?.nome;
            if so(a, "confirmacao").map(|x| x.trim()) != Some(nome.trim()) {
                bail!("para apagar, digite o nome do usuário exatamente: {nome}");
            }
            b.apagar_usuario(u)
        }
        "abandonar" => {
            e.b()?.abandonar(i(a, "sessao")?)?;
            Ok(json!({"ok": true}))
        }
        "marcar_ajuda" => {
            e.b()?.marcar_ajuda(i(a, "sessao")?, s(a, "questao")?)?;
            Ok(json!({"ok": true}))
        }
        "marcar_causa" => {
            e.b()?.marcar_causa(i(a, "resposta")?, s(a, "causa")?)?;
            Ok(json!({"ok": true}))
        }
        "sessoes_recentes" => Ok(json!(e.b()?.sessoes_recentes(i(a, "usuario")?, a.get("limite").and_then(|x| x.as_u64()).unwrap_or(30) as usize)?)),
        "buscar" => {
            let f: Filtro = serde_json::from_value(a.get("filtro").cloned().unwrap_or(json!({})))?;
            e.b()?.buscar(&f)
        }
        "questao" => e.b()?.questao_tela(s(a, "questao")?, false),
        "arvore_taxon" => Ok(json!(e.b()?.arvore_taxon()?)),
        "marcar" => {
            let ligar = a.get("ligar").and_then(|x| x.as_bool()).unwrap_or(true);
            e.b()?.marcar(i(a, "usuario")?, s(a, "questao")?, s(a, "tipo")?, so(a, "texto"), ligar)?;
            Ok(json!({"ok": true}))
        }
        "cadernos" => Ok(json!(e.b()?.listar_cadernos(i(a, "usuario")?)?)),
        "criar_caderno" => {
            let b = e.b()?;
            let ids: Vec<String> = match a.get("filtro") {
                Some(fv) if !fv.is_null() => {
                    let mut f: Filtro = serde_json::from_value(fv.clone())?;
                    let u = i(a, "usuario")?;
                    f.usuario = Some(u);
                    // as melhores do filtro pela ordem de estudo, não as primeiras por id (D-026)
                    let todos = b.ids_filtrados(&f, 20_000)?;
                    let conc = f.concurso.clone().or_else(|| b.usuario(u).ok().and_then(|x| x.concurso_ativo));
                    let mut rng = summa_motor::num::Rng::new(0x5EED ^ u as u64);
                    b.ordenar_por_valor(u, conc.as_deref(), todos, a.get("max").and_then(|x| x.as_u64()).unwrap_or(200) as usize, &mut rng)?
                }
                _ => a.get("ids").and_then(|x| x.as_array()).map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
            };
            let id = b.criar_caderno(i(a, "usuario")?, s(a, "nome")?, &ids, a.get("filtro"))?;
            Ok(json!({"id": id, "questoes": ids.len()}))
        }
        "adicionar_caderno" => {
            e.b()?.adicionar_ao_caderno(i(a, "caderno")?, s(a, "questao")?)?;
            Ok(json!({"ok": true}))
        }
        "prompt_estudo" => Ok(json!({"texto": e.b()?.prompt_estudo_modo(s(a, "questao")?, a.get("usuario").and_then(|x| x.as_i64()), ModoIa::de(so(a, "modo")))?})),
        "prompt_treinador" => Ok(json!({"texto": e.b()?.prompt_treinador(i(a, "usuario")?, s(a, "concurso")?, ModoIa::de(so(a, "modo")))?})),
        "prompt_correcao" => Ok(json!({"texto": e.b()?.prompt_correcao(i(a, "resposta")?)?})),
        "colar_correcao" => {
            let v = crate::prompts::extrair_bloco(s(a, "texto")?)?;
            let b = e.b()?;
            let r = b.importar_valor(&v, "colada", &Default::default(), &Default::default())?;
            Ok(json!({"relatorio": r, "correcao": v}))
        }
        "processar_entrada" => {
            let b = e.b()?;
            let p = b.pasta.clone();
            let r = b.processar_entrada(&p)?;
            Ok(json!(r.into_iter().map(|(n, x)| json!({"arquivo": n, "ok": x.is_ok(), "resultado": match x { Ok(r) => json!(r), Err(e) => json!(e) }})).collect::<Vec<_>>()))
        }
        "importar_arquivo" => Ok(json!(e.b()?.importar_arquivo(&PathBuf::from(s(a, "caminho")?))?)),
        "importar_orbita" => {
            let b = e.b()?;
            let p = b.pasta.clone();
            Ok(json!(b.importar_orbita(&PathBuf::from(s(a, "caminho")?), &p)?))
        }
        "exportar_desempenho" => e.b()?.exportar_desempenho(i(a, "usuario")?, s(a, "concurso")?),
        "revisao" => {
            let b = e.b()?;
            let u = i(a, "usuario")?;
            let prova = match so(a, "concurso") {
                Some(c) => {
                    let cc = b.concurso(c)?;
                    Some(b.horizonte(u, &cc)?.prova)
                }
                None => None,
            };
            let ag = b.agenda_revisao(u, prova)?;
            let fila = summa_motor::fsrs::fila(&ag, crate::analise::fim_do_dia(agora()));
            // previsão de carga para os próximos 14 dias
            let dia = 86_400_000i64;
            let hoje = crate::analise::fim_do_dia(agora());
            let carga: Vec<usize> = (0..14).map(|k| ag.iter().filter(|x| x.vence > hoje + (k - 1) * dia && x.vence <= hoje + k * dia).count()).collect();
            Ok(json!({"vencidas": fila.len(), "total": ag.len(), "importantes": fila.iter().filter(|x| x.importante).count(), "carga_14_dias": carga}))
        }
        // ---- foco (D-053): blocos com começo, fim, pausas com motivo, distrações e nota
        "registrar_foco" => {
            e.b()?.registrar_foco(i(a, "usuario")?, s(a, "tipo")?, a.get("minutos").and_then(|x| x.as_f64()).unwrap_or(0.0))?;
            Ok(json!({"ok": true}))
        }
        "foco_registrar" => {
            let ms = a.get("ms").and_then(|x| x.as_i64())
                .or_else(|| a.get("minutos").and_then(|x| x.as_f64()).map(|m| (m * 60_000.0).round() as i64)).unwrap_or(0);
            e.b()?.foco_registrar(i(a, "usuario")?, s(a, "tipo")?, ms, a.get("extra").cloned().unwrap_or(json!({})))
        }
        "foco_comecar" => {
            let n: crate::foco::NovoBloco = serde_json::from_value(a.clone())?;
            e.b()?.foco_comecar(i(a, "usuario")?, n)
        }
        "foco_aberto" => e.b()?.foco_aberto(i(a, "usuario")?),
        "foco_pausar" => e.b()?.foco_pausar(i(a, "bloco")?, so(a, "motivo").unwrap_or("outro")),
        "foco_retomar" => e.b()?.foco_retomar(i(a, "bloco")?),
        "foco_distracao" => e.b()?.foco_distracao(i(a, "bloco")?),
        "foco_estender" => e.b()?.foco_estender(i(a, "bloco")?, a.get("min").and_then(|x| x.as_f64()).unwrap_or(5.0)),
        "foco_pulso" => e.b()?.foco_pulso(i(a, "bloco")?),
        "foco_terminar" => e.b()?.foco_terminar(i(a, "bloco")?, s(a, "estado")?, a.get("nota").and_then(|x| x.as_i64()), so(a, "anotacao")),
        "foco_avaliar" => e.b()?.foco_avaliar(i(a, "bloco")?, a.get("nota").and_then(|x| x.as_i64()), so(a, "anotacao")),
        "resumo_foco" => e.b()?.resumo_foco(i(a, "usuario")?, so(a, "concurso"), agora()),
        // ---- estatísticas e relatórios (D-054)
        "relatorio" => e.b()?.relatorio_periodo(i(a, "usuario")?, so(a, "concurso"), so(a, "periodo").unwrap_or("semana"),
            a.get("n").and_then(|x| x.as_i64()).unwrap_or(30), so(a, "data")),
        "bosque" => e.b()?.bosque(i(a, "usuario")?, so(a, "concurso"), a.get("ini").and_then(|x| x.as_i64()), a.get("fim").and_then(|x| x.as_i64())),
        "descobertas" => e.b()?.descobertas(i(a, "usuario")?, so(a, "concurso")),
        "midia" => {
            let b = e.b()?;
            let rel = s(a, "caminho")?.trim_start_matches('/');
            if rel.contains("..") {
                bail!("caminho inválido");
            }
            let p = b.pasta.join(rel);
            let bytes = std::fs::read(&p).map_err(|_| anyhow!("imagem não encontrada: {rel}"))?;
            let tipo = match p.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase().as_str() {
                "jpg" | "jpeg" => "image/jpeg",
                "gif" => "image/gif",
                "webp" => "image/webp",
                "svg" => "image/svg+xml",
                _ => "image/png",
            };
            Ok(json!({"url": format!("data:{tipo};base64,{}", base64(&bytes))}))
        }
        "salvar_midia" => {
            // imagem colada (data URL) -> midia/coladas/<hash>.png
            let b = e.b()?;
            let url = s(a, "url")?;
            let dados = url.split(',').nth(1).ok_or_else(|| anyhow!("data URL inválida"))?;
            let bytes = de_base64(dados)?;
            use sha2::Digest;
            let h: String = sha2::Sha256::digest(&bytes).iter().take(8).map(|x| format!("{x:02x}")).collect();
            let dir = b.pasta.join("midia").join("coladas");
            std::fs::create_dir_all(&dir)?;
            let nome = format!("{h}.png");
            std::fs::write(dir.join(&nome), bytes)?;
            Ok(json!({"caminho": format!("midia/coladas/{nome}")}))
        }
        "estatisticas" => e.b()?.estatisticas(),
        "reportar" => {
            let susp = a.get("suspender").and_then(|x| x.as_bool()).unwrap_or(false);
            let id = e.b()?.reportar(i(a, "usuario")?, s(a, "questao")?, s(a, "motivo")?, so(a, "texto"), susp)?;
            Ok(json!({"id": id}))
        }
        "reportes" => Ok(json!(e.b()?.listar_reportes(a.get("abertos").and_then(|x| x.as_bool()).unwrap_or(true))?)),
        // biblioteca de aulas (`aulas/*.html` com o bloco de metadados summa-aula)
        "aulas" => {
            let f: crate::aulas::FiltroAulas = serde_json::from_value(a.get("filtro").cloned().filter(|x| !x.is_null()).unwrap_or(json!({})))?;
            Ok(json!(e.b()?.aulas(&f)?))
        }
        "aulas_da_questao" => Ok(json!(e.b()?.aulas_da_questao(s(a, "questao")?, a.get("usuario").and_then(|x| x.as_i64()))?)),
        "prompt_aula" => Ok(json!({"texto": e.b()?.prompt_continuar_aula_modo(s(a, "arquivo")?, a.get("usuario").and_then(|x| x.as_i64()), ModoIa::de(so(a, "modo")))?})),
        outro => bail!("ação '{outro}' desconhecida"),
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64(d: &[u8]) -> String {
    let mut out = String::with_capacity(d.len() * 4 / 3 + 4);
    for ch in d.chunks(3) {
        let b = [ch[0], *ch.get(1).unwrap_or(&0), *ch.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if ch.len() > 1 { B64[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if ch.len() > 2 { B64[n as usize & 63] as char } else { '=' });
    }
    out
}

pub fn de_base64(s: &str) -> Result<Vec<u8>> {
    let mut tab = [255u8; 256];
    for (k, c) in B64.iter().enumerate() {
        tab[*c as usize] = k as u8;
    }
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut buf = 0u32;
    let mut n = 0;
    for c in s.bytes() {
        if c == b'=' || c.is_ascii_whitespace() {
            continue;
        }
        let v = tab[c as usize];
        if v == 255 {
            bail!("base64 inválido");
        }
        buf = (buf << 6) | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((buf >> n) as u8);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod testes {
    #[test]
    fn base64_ida_e_volta() {
        for t in [&b""[..], b"a", b"ab", b"abc", b"summa cum laude"] {
            assert_eq!(super::de_base64(&super::base64(t)).unwrap(), t);
        }
        assert_eq!(super::base64(b"Man"), "TWFu");
    }
}
