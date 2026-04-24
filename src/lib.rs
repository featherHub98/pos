use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::Write;
use chrono::{FixedOffset, Utc};
use serialport;

#[derive(Serialize, Deserialize)]
pub struct OrderItem {
    pub name: String,
    pub price: f64,
    pub quantity: i32,
}

#[tauri::command]
async fn process_sale(items: Vec<OrderItem>, total: f64) -> Result<String, String> {
    let offset = FixedOffset::east_opt(3600).unwrap(); 
    let timestamp = Utc::now().with_timezone(&offset).format("%Y-%m-%d %H:%M:%S").to_string();
    
    // Get the folder where the .exe is
    let mut log_path = std::env::current_exe().map_err(|e| e.to_string())?;
    log_path.pop(); // Remove the .exe name from the path
    log_path.push("sales_log.txt"); // Add the filename

    let mut sale_line = format!("\n--- Sale at {} ---\nTotal: {:.3} TND\nItems:\n", timestamp, total);
    for item in items.iter() {
        sale_line.push_str(&format!("- {} x{}: {:.3} TND\n", item.name, item.quantity, item.price));
    }

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path) // Use the dynamic path
        .map_err(|e| e.to_string())?;

    file.write_all(sale_line.as_bytes()).map_err(|e| e.to_string())?;
    let _ = print_thermal_receipt(&items, total, &timestamp);

    Ok(format!("Sale processed successfully at {}!", timestamp))
}

#[tauri::command]
async fn save_csv_file(data: String, filename: String) -> Result<String, String> {
    let mut csv_path = std::env::current_exe().map_err(|e| e.to_string())?;
    csv_path.pop(); 
    csv_path.push(&filename);

    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(csv_path) // Use the dynamic path
        .map_err(|e| e.to_string())?;

    file.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
    Ok(format!("Exported to {}", filename))
}

// Internal helper function (not a tauri command)
fn print_thermal_receipt(items: &Vec<OrderItem>, total: f64, timestamp: &str) -> Result<(), String> {
    let esc_init = [0x1B, 0x40];
    let esc_align_center = [0x1B, 0x61, 0x01];
    let esc_align_left = [0x1B, 0x61, 0x00];
    let esc_cut = [0x1D, 0x56, 0x41, 0x10]; 
    let esc_bold_on = [0x1B, 0x45, 0x01];
    let esc_bold_off = [0x1B, 0x45, 0x00];

    let mut receipt = Vec::new();
    receipt.extend_from_slice(&esc_init);
    receipt.extend_from_slice(&esc_align_center);
    receipt.extend_from_slice(&esc_bold_on);
    receipt.extend_from_slice(b"FAST FOOD TUNISIA\n");
    receipt.extend_from_slice(&esc_bold_off);
    receipt.extend_from_slice(format!("Date: {}\n", timestamp).as_bytes());
    receipt.extend_from_slice(b"--------------------------------\n");
    
    receipt.extend_from_slice(&esc_align_left);
    for item in items {
        let line = format!("{:<18} x{} {:>7.3}\n", item.name, item.quantity, item.price * item.quantity as f64);
        receipt.extend_from_slice(line.as_bytes());
    }
    
    receipt.extend_from_slice(b"--------------------------------\n");
    receipt.extend_from_slice(&esc_bold_on);
    receipt.extend_from_slice(format!("TOTAL: {:>18.3} TND\n", total).as_bytes());
    receipt.extend_from_slice(&esc_bold_off);
    receipt.extend_from_slice(b"\nThank you for your visit!\n\n\n\n");
    receipt.extend_from_slice(&esc_cut);

    // Try to open COM3 (Ensure your printer is on this port or change it)
    let mut port = serialport::new("COM3", 9600)
        .timeout(std::time::Duration::from_millis(1000))
        .open()
        .map_err(|e| e.to_string())?;

    port.write_all(&receipt).map_err(|e: std::io::Error| e.to_string())?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_sql::Builder::default().build())
        .invoke_handler(tauri::generate_handler![process_sale, save_csv_file])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}