#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut window = cellweft_egui::Desktop::new(shelf_check::application(), None);
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--help" | "-h" => {
                println!("shelf-check-desktop [--no-motion]  仅使用内存，关闭后清空");
                return Ok(());
            }
            "--no-motion" => window.set_reduced_motion(true),
            _ => return Err("不支持此参数，请用 --help 查看用法".into()),
        }
    }
    window.launch("dev.cellweft.shelfcheck")?;
    Ok(())
}
