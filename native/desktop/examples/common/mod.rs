use std::{env, error::Error, path::PathBuf};

pub fn run(default: &str) -> Result<(), Box<dyn Error>> {
    let mut args = env::args_os().skip(1);
    let mut app = String::from(default);
    let mut storage = None;
    let mut reduced = false;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--app") => {
                app = args
                    .next()
                    .and_then(|n| n.into_string().ok())
                    .ok_or("缺少页面名称")?
            }
            Some("--no-motion") if !reduced => reduced = true,
            Some("--memory") if storage.is_none() => storage = Some(None),
            Some("--state") if storage.is_none() => {
                storage = Some(Some(PathBuf::from(args.next().ok_or("缺少文件路径")?)))
            }
            Some("--help" | "-h") => {
                println!(
                    "{default} [--app studio|settings|profile|gallery|monitor|adjust|flow|layers] [--no-motion] [--memory | --state FILE]"
                );
                return Ok(());
            }
            _ => return Err("未知或重复的参数，请使用 --help 查看用法".into()),
        }
    }
    let session = cellweft_catalog::application(&app).ok_or("未注册该页面")?;
    let file = match storage {
        Some(path) => path,
        None => Some(cellweft_egui::default_file(session.id())?),
    };
    let mut window = cellweft_egui::Desktop::new(session, file);
    window.set_reduced_motion(reduced);
    window.launch("dev.cellweft.desktop")?;
    Ok(())
}
