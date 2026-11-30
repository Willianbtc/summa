//! Summa para Windows. A janela mostra as telas de `app/ui/` e toda a lógica vive no
//! `summa-nucleo` (o mesmo usado pela linha de comando da IA).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde_json::Value;
use std::sync::Mutex;
use summa_nucleo::api::{despachar, Estado};
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_updater::UpdaterExt;

struct App(Mutex<Estado>);

/// Porta única das telas: `invoke("summa", {acao, args})`.
#[tauri::command]
fn summa(estado: State<App>, acao: String, args: Value) -> Result<Value, String> {
    let mut e = estado.0.lock().map_err(|_| "estado travado".to_string())?;
    let r = despachar(&mut e, &acao, &args).map_err(|e| format!("{e:#}"))?;
    if acao == "escolher_pasta" {
        if let Some(b) = &e.banco {
            copiar_cli(&b.pasta);
        }
    }
    Ok(r)
}

/// Põe uma cópia de `summa.exe` (instalado ao lado do app) na pasta do atleta: a IA do
/// estudante roda `./summa.exe` ali mesmo, sem mexer no PATH do Windows.
fn copiar_cli(pasta: &std::path::Path) {
    let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) else { return };
    let origem = dir.join("summa.exe");
    let destino = pasta.join("summa.exe");
    // Compara o conteúdo, não só o tamanho: duas versões podem ter o mesmo tamanho, e um
    // summa.exe velho na pasta faz a IA ler números errados (o banco o recusa desde o esquema 5).
    let diferente = match (std::fs::read(&origem), std::fs::read(&destino)) {
        (Ok(a), Ok(b)) => a != b,
        (Ok(_), Err(_)) => true,
        _ => false,
    };
    if diferente {
        let _ = std::fs::copy(&origem, &destino);
    }
}

#[tauri::command]
async fn escolher_pasta(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let p = app.dialog().file().set_title("Escolha a pasta do atleta").blocking_pick_folder();
    Ok(p.and_then(|x| x.into_path().ok()).map(|x| x.to_string_lossy().to_string()))
}

#[tauri::command]
async fn escolher_arquivo(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let p = app.dialog().file().add_filter("JSON", &["json"]).set_title("Importar arquivo").blocking_pick_file();
    Ok(p.and_then(|x| x.into_path().ok()).map(|x| x.to_string_lossy().to_string()))
}

#[tauri::command]
fn tela_cheia(janela: tauri::WebviewWindow, ativo: Option<bool>) -> Result<bool, String> {
    let atual = janela.is_fullscreen().map_err(|e| e.to_string())?;
    let novo = ativo.unwrap_or(!atual);
    janela.set_fullscreen(novo).map_err(|e| e.to_string())?;
    Ok(novo)
}

#[tauri::command]
fn abrir_no_explorer(caminho: String) -> Result<(), String> {
    std::process::Command::new("explorer").arg(caminho).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// Atualização automática: o app lê `latest.json` da última versão no GitHub (Releases).
/// O instalador novo só é aceito com a assinatura da chave do projeto (pubkey no tauri.conf.json).
#[tauri::command]
async fn verificar_atualizacao(app: tauri::AppHandle) -> Result<Option<Value>, String> {
    let atualizador = app.updater().map_err(|e| e.to_string())?;
    match atualizador.check().await.map_err(|e| e.to_string())? {
        Some(a) => Ok(Some(serde_json::json!({"versao": a.version, "atual": a.current_version, "notas": a.body}))),
        None => Ok(None),
    }
}

/// Baixa, confere a assinatura, instala (instalador do Windows em modo rápido) e reabre o app.
#[tauri::command]
async fn instalar_atualizacao(app: tauri::AppHandle) -> Result<(), String> {
    let atualizador = app.updater().map_err(|e| e.to_string())?;
    let Some(a) = atualizador.check().await.map_err(|e| e.to_string())? else { return Ok(()) };
    a.download_and_install(|_, _| {}, || {}).await.map_err(|e| e.to_string())?;
    app.restart()
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let estado = Estado::iniciar();
            if let Some(b) = &estado.banco {
                copiar_cli(&b.pasta);
            }
            app.manage(App(Mutex::new(estado)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![summa, escolher_pasta, escolher_arquivo, tela_cheia, abrir_no_explorer, verificar_atualizacao, instalar_atualizacao])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Summa");
}
