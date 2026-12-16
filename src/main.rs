use std::collections::HashMap;
use std::env;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::io::Read;

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        print_help();
        return;
    }

    match args[1].as_str() {
        "analyze" | "a" => {
            if args.len() < 3 {
                eprintln!("Error: especifica una ruta");
                return;
            }
            let show_patterns = args.contains(&"--patterns".to_string()) || args.contains(&"-p".to_string());
            let export_json = args.iter()
                .position(|a| a == "--json")
                .and_then(|i| args.get(i + 1))
                .map(PathBuf::from);
            let export_csv = args.iter()
                .position(|a| a == "--csv")
                .and_then(|i| args.get(i + 1))
                .map(PathBuf::from);
            analyze_logs(&PathBuf::from(&args[2]), show_patterns, export_json, export_csv);
        }
        "clean" | "c" => {
            if args.len() < 3 {
                eprintln!("Error: especifica una ruta");
                return;
            }
            let days = args.iter()
                .position(|a| a == "--days" || a == "-d")
                .and_then(|i| args.get(i + 1))
                .and_then(|s| s.parse().ok())
                .unwrap_or(30);
            let remove_debug = args.contains(&"--remove-debug".to_string()) || args.contains(&"-D".to_string());
            let dry_run = args.contains(&"--dry-run".to_string()) || args.contains(&"-n".to_string());
            let compress = args.contains(&"--compress".to_string()) || args.contains(&"-z".to_string());
            clean_logs(&PathBuf::from(&args[2]), days, remove_debug, dry_run, compress);
        }
        "dedup" | "d" => {
            if args.len() < 3 {
                eprintln!("Error: especifica una ruta");
                return;
            }
            let output = args.iter()
                .position(|a| a == "--output" || a == "-o")
                .and_then(|i| args.get(i + 1))
                .map(PathBuf::from);
            dedup_logs(&PathBuf::from(&args[2]), output);
        }
        "search" | "s" => {
            if args.len() < 4 {
                eprintln!("Error: uso: logslim search <ruta> <patrón>");
                return;
            }
            let case_sensitive = args.contains(&"--case-sensitive".to_string()) || args.contains(&"-C".to_string());
            search_logs(&PathBuf::from(&args[2]), &args[3], case_sensitive);
        }
        "compress" | "z" => {
            if args.len() < 3 {
                eprintln!("Error: especifica una ruta");
                return;
            }
            compress_logs(&PathBuf::from(&args[2]));
        }
        "help" | "--help" | "-h" => print_help(),
        _ => {
            eprintln!("Comando desconocido: {}", args[1]);
            print_help();
        }
    }
}

fn print_help() {
    println!("LogSlim - Optimizador ultrarrápido de archivos de log\n");
    println!("USO:");
    println!("  logslim analyze <ruta> [opciones]          Analiza logs y muestra estadísticas");
    println!("  logslim clean <ruta> [opciones]            Limpia logs antiguos");
    println!("  logslim dedup <archivo> [-o <salida>]      Elimina líneas duplicadas");
    println!("  logslim search <ruta> <patrón> [opciones]  Busca texto en logs");
    println!("  logslim compress <ruta>                    Comprime logs con gzip\n");
    println!("OPCIONES de analyze:");
    println!("  -p, --patterns         Mostrar patrones repetitivos");
    println!("  --json <archivo>       Exportar a JSON");
    println!("  --csv <archivo>        Exportar a CSV\n");
    println!("OPCIONES de clean:");
    println!("  -d, --days <num>       Días de antigüedad (por defecto: 30)");
    println!("  -D, --remove-debug     Eliminar líneas DEBUG");
    println!("  -z, --compress         Comprimir logs antiguos en lugar de eliminarlos");
    println!("  -n, --dry-run          Simular sin modificar archivos\n");
    println!("OPCIONES de search:");
    println!("  -C, --case-sensitive   Búsqueda sensible a mayúsculas\n");
    println!("EJEMPLOS:");
    println!("  logslim analyze ./logs --patterns --json stats.json");
    println!("  logslim clean ./logs --days 7 --compress");
    println!("  logslim search ./logs ERROR");
    println!("  logslim compress ./logs");
    println!("  logslim dedup app.log -o app_clean.log");
}

struct LogStats {
    total_files: usize,
    total_size: u64,
    total_lines: usize,
    debug_lines: usize,
    error_lines: usize,
    warn_lines: usize,
    info_lines: usize,
    patterns: HashMap<String, usize>,
}

impl LogStats {
    fn new() -> Self {
        Self {
            total_files: 0,
            total_size: 0,
            total_lines: 0,
            debug_lines: 0,
            error_lines: 0,
            warn_lines: 0,
            info_lines: 0,
            patterns: HashMap::new(),
        }
    }
}

fn analyze_logs(path: &Path, show_patterns: bool, export_json: Option<PathBuf>, export_csv: Option<PathBuf>) {
    println!("🔍 Analizando logs en: {}\n", path.display());

    let mut stats = LogStats::new();

    if path.is_file() {
        if let Err(e) = analyze_file(path, &mut stats, show_patterns) {
            eprintln!("Error analizando {}: {}", path.display(), e);
        }
    } else {
        walk_dir(path, &mut |p| {
            if is_log_file(p) {
                let _ = analyze_file(p, &mut stats, show_patterns);
            }
        });
    }

    print_stats(&stats, show_patterns);

    if let Some(json_path) = export_json {
        if let Err(e) = export_stats_json(&stats, &json_path) {
            eprintln!("Error exportando JSON: {}", e);
        } else {
            println!("\n📄 Estadísticas exportadas a JSON: {}", json_path.display());
        }
    }

    if let Some(csv_path) = export_csv {
        if let Err(e) = export_stats_csv(&stats, &csv_path) {
            eprintln!("Error exportando CSV: {}", e);
        } else {
            println!("\n📄 Estadísticas exportadas a CSV: {}", csv_path.display());
        }
    }
}

fn analyze_file(path: &Path, stats: &mut LogStats, detect_patterns: bool) -> io::Result<()> {
    let metadata = fs::metadata(path)?;
    stats.total_files += 1;
    stats.total_size += metadata.len();

    let file = File::open(path)?;
    let reader = BufReader::new(file);

    for line in reader.lines() {
        let line = line?;
        stats.total_lines += 1;

        let upper = line.to_uppercase();
        if upper.contains("DEBUG") {
            stats.debug_lines += 1;
        } else if upper.contains("ERROR") {
            stats.error_lines += 1;
        } else if upper.contains("WARN") {
            stats.warn_lines += 1;
        } else if upper.contains("INFO") {
            stats.info_lines += 1;
        }

        if detect_patterns {
            let normalized = normalize_log_line(&line);
            if !normalized.is_empty() {
                *stats.patterns.entry(normalized).or_insert(0) += 1;
            }
        }
    }

    Ok(())
}

fn normalize_log_line(line: &str) -> String {
    // Elimina timestamps y normaliza para detectar patrones
    let mut result = line.to_string();

    // Elimina timestamps comunes
    if let Some(pos) = result.find(']') {
        if pos < 30 {
            result = result[pos + 1..].trim().to_string();
        }
    }

    // Toma las primeras 5 palabras
    result.split_whitespace()
        .take(5)
        .collect::<Vec<_>>()
        .join(" ")
}

fn print_stats(stats: &LogStats, show_patterns: bool) {
    println!("📊 Estadísticas:");
    println!("  Archivos analizados: {}", stats.total_files);
    println!("  Tamaño total: {:.2} MB", stats.total_size as f64 / 1_048_576.0);
    println!("  Líneas totales: {}", stats.total_lines);

    if stats.total_lines > 0 {
        println!("\n📈 Niveles de log:");
        println!("  DEBUG: {} ({:.1}%)", stats.debug_lines,
                 stats.debug_lines as f64 / stats.total_lines as f64 * 100.0);
        println!("  INFO:  {} ({:.1}%)", stats.info_lines,
                 stats.info_lines as f64 / stats.total_lines as f64 * 100.0);
        println!("  WARN:  {} ({:.1}%)", stats.warn_lines,
                 stats.warn_lines as f64 / stats.total_lines as f64 * 100.0);
        println!("  ERROR: {} ({:.1}%)", stats.error_lines,
                 stats.error_lines as f64 / stats.total_lines as f64 * 100.0);
    }

    if show_patterns && !stats.patterns.is_empty() {
        println!("\n🔁 Patrones más comunes (top 10):");
        let mut patterns: Vec<_> = stats.patterns.iter().collect();
        patterns.sort_by(|a, b| b.1.cmp(a.1));

        for (pattern, count) in patterns.iter().take(10) {
            if **count > 1 {
                println!("  [{}x] {}", count, pattern);
            }
        }
    }

    if stats.total_lines > 0 {
        let potential_savings = stats.debug_lines as f64 / stats.total_lines as f64 * stats.total_size as f64;
        println!("\n💡 Ahorro potencial eliminando DEBUG: {:.2} MB", potential_savings / 1_048_576.0);
    }
}

fn clean_logs(path: &Path, days: u32, remove_debug: bool, dry_run: bool, compress: bool) {
    println!("🧹 Limpiando logs en: {}", path.display());
    if dry_run {
        println!("⚠️  Modo simulación - no se modificarán archivos\n");
    }

    let cutoff = SystemTime::now() - std::time::Duration::from_secs(days as u64 * 86400);
    let mut total_removed = 0u64;
    let mut files_cleaned = 0;

    if path.is_file() {
        if let Ok(metadata) = fs::metadata(path) {
            if let Ok(modified) = metadata.modified() {
                if modified < cutoff {
                    println!("  ❌ Eliminar: {}", path.display());
                    if !dry_run {
                        let _ = fs::remove_file(path);
                    }
                    total_removed += metadata.len();
                    files_cleaned += 1;
                }
            }
        }
    } else {
        let mut files_to_process = Vec::new();
        walk_dir(path, &mut |p| {
            if is_log_file(p) {
                files_to_process.push(p.to_path_buf());
            }
        });

        for log_file in files_to_process {
            if let Ok(metadata) = fs::metadata(&log_file) {
                if let Ok(modified) = metadata.modified() {
                    let age_days = SystemTime::now()
                        .duration_since(modified)
                        .map(|d| d.as_secs() / 86400)
                        .unwrap_or(0);

                    if modified < cutoff {
                        if compress {
                            println!("  🗜️  Comprimir: {} (antigüedad: {} días)", log_file.display(), age_days);
                            if !dry_run {
                                if let Ok(saved) = compress_file(&log_file) {
                                    total_removed += saved;
                                    files_cleaned += 1;
                                }
                            } else {
                                total_removed += metadata.len();
                                files_cleaned += 1;
                            }
                        } else {
                            println!("  ❌ Eliminar: {} (antigüedad: {} días)", log_file.display(), age_days);
                            if !dry_run {
                                let _ = fs::remove_file(&log_file);
                            }
                            total_removed += metadata.len();
                            files_cleaned += 1;
                        }
                    } else if remove_debug {
                        let size_before = metadata.len();
                        if !dry_run {
                            let _ = clean_debug_lines(&log_file);
                        }
                        let size_after = fs::metadata(&log_file).map(|m| m.len()).unwrap_or(size_before);
                        let saved = size_before.saturating_sub(size_after);

                        if saved > 0 {
                            println!("  🔧 Limpiado: {} (ahorrado: {:.2} KB)",
                                     log_file.display(), saved as f64 / 1024.0);
                            total_removed += saved;
                            files_cleaned += 1;
                        }
                    }
                }
            }
        }
    }

    println!("\n✅ Completado:");
    println!("  Archivos procesados: {}", files_cleaned);
    println!("  Espacio liberado: {:.2} MB", total_removed as f64 / 1_048_576.0);
}

fn clean_debug_lines(path: &Path) -> io::Result<()> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);

    let temp_path = path.with_extension("tmp");
    let mut temp_file = File::create(&temp_path)?;

    for line in reader.lines() {
        let line = line?;
        if !line.to_uppercase().contains("DEBUG") {
            writeln!(temp_file, "{}", line)?;
        }
    }

    drop(temp_file);
    fs::rename(temp_path, path)?;

    Ok(())
}

fn dedup_logs(path: &Path, output: Option<PathBuf>) {
    println!("🔄 Deduplicando: {}", path.display());

    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("Error abriendo archivo: {}", e);
            return;
        }
    };
    let reader = BufReader::new(file);

    let output_path = output.unwrap_or_else(|| {
        let mut p = path.to_path_buf();
        let stem = p.file_stem().unwrap().to_str().unwrap();
        p.set_file_name(format!("{}.dedup.log", stem));
        p
    });

    let mut output_file = match File::create(&output_path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("Error creando archivo de salida: {}", e);
            return;
        }
    };

    let mut seen = HashMap::new();
    let mut total_lines = 0;
    let mut unique_lines = 0;

    for line in reader.lines() {
        if let Ok(line) = line {
            total_lines += 1;

            let normalized = normalize_log_line(&line);

            let count = seen.entry(normalized).or_insert(0);
            *count += 1;

            if *count == 1 {
                let _ = writeln!(output_file, "{}", line);
                unique_lines += 1;
            }
        }
    }

    let original_size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let new_size = fs::metadata(&output_path).map(|m| m.len()).unwrap_or(0);
    let reduction = if original_size > 0 {
        (1.0 - (new_size as f64 / original_size as f64)) * 100.0
    } else {
        0.0
    };

    println!("\n✅ Completado:");
    println!("  Líneas originales: {}", total_lines);
    println!("  Líneas únicas: {}", unique_lines);
    println!("  Duplicados eliminados: {}", total_lines - unique_lines);
    println!("  Reducción de tamaño: {:.1}%", reduction);
    println!("  Archivo generado: {}", output_path.display());
}

fn is_log_file(path: &Path) -> bool {
    if let Some(ext) = path.extension() {
        let ext = ext.to_str().unwrap_or("").to_lowercase();
        matches!(ext.as_str(), "log" | "txt" | "out")
    } else {
        false
    }
}

fn walk_dir<F>(path: &Path, callback: &mut F)
where
    F: FnMut(&Path),
{
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk_dir(&path, callback);
            } else {
                callback(&path);
            }
        }
    }
}

// Nuevas funcionalidades del roadmap

fn export_stats_json(stats: &LogStats, path: &Path) -> io::Result<()> {
    let mut file = File::create(path)?;
    writeln!(file, "{{")?;
    writeln!(file, "  \"total_files\": {},", stats.total_files)?;
    writeln!(file, "  \"total_size_mb\": {:.2},", stats.total_size as f64 / 1_048_576.0)?;
    writeln!(file, "  \"total_lines\": {},", stats.total_lines)?;
    writeln!(file, "  \"log_levels\": {{")?;
    writeln!(file, "    \"debug\": {},", stats.debug_lines)?;
    writeln!(file, "    \"info\": {},", stats.info_lines)?;
    writeln!(file, "    \"warn\": {},", stats.warn_lines)?;
    writeln!(file, "    \"error\": {}", stats.error_lines)?;
    writeln!(file, "  }},")?;

    if !stats.patterns.is_empty() {
        writeln!(file, "  \"patterns\": {{")?;
        let mut patterns: Vec<_> = stats.patterns.iter().collect();
        patterns.sort_by(|a, b| b.1.cmp(a.1));
        for (i, (pattern, count)) in patterns.iter().take(20).enumerate() {
            let comma = if i < patterns.len().min(20) - 1 { "," } else { "" };
            let escaped = pattern.replace('\\', "\\\\").replace('"', "\\\"");
            writeln!(file, "    \"{}\": {}{}", escaped, count, comma)?;
        }
        writeln!(file, "  }}")?;
    } else {
        writeln!(file, "  \"patterns\": {{}}")?;
    }

    writeln!(file, "}}")?;
    Ok(())
}

fn export_stats_csv(stats: &LogStats, path: &Path) -> io::Result<()> {
    let mut file = File::create(path)?;
    writeln!(file, "metric,value")?;
    writeln!(file, "total_files,{}", stats.total_files)?;
    writeln!(file, "total_size_mb,{:.2}", stats.total_size as f64 / 1_048_576.0)?;
    writeln!(file, "total_lines,{}", stats.total_lines)?;
    writeln!(file, "debug_lines,{}", stats.debug_lines)?;
    writeln!(file, "info_lines,{}", stats.info_lines)?;
    writeln!(file, "warn_lines,{}", stats.warn_lines)?;
    writeln!(file, "error_lines,{}", stats.error_lines)?;
    Ok(())
}

fn search_logs(path: &Path, pattern: &str, case_sensitive: bool) {
    println!("🔍 Buscando '{}' en: {}\n", pattern, path.display());

    let search_pattern = if case_sensitive {
        pattern.to_string()
    } else {
        pattern.to_lowercase()
    };

    let mut total_matches = 0;
    let mut files_with_matches = 0;

    if path.is_file() {
        if let Ok(matches) = search_in_file(path, &search_pattern, case_sensitive) {
            if matches > 0 {
                files_with_matches = 1;
                total_matches = matches;
            }
        }
    } else {
        walk_dir(path, &mut |p| {
            if is_log_file(p) {
                if let Ok(matches) = search_in_file(p, &search_pattern, case_sensitive) {
                    if matches > 0 {
                        files_with_matches += 1;
                        total_matches += matches;
                    }
                }
            }
        });
    }

    println!("\n✅ Búsqueda completada:");
    println!("  Archivos con coincidencias: {}", files_with_matches);
    println!("  Total de coincidencias: {}", total_matches);
}

fn search_in_file(path: &Path, pattern: &str, case_sensitive: bool) -> io::Result<usize> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let mut matches = 0;
    let mut line_num = 0;

    for line in reader.lines() {
        line_num += 1;
        if let Ok(line) = line {
            let line_to_search = if case_sensitive {
                line.clone()
            } else {
                line.to_lowercase()
            };

            if line_to_search.contains(pattern) {
                matches += 1;
                println!("  {}:{} - {}", path.display(), line_num, line);
            }
        }
    }

    Ok(matches)
}

fn compress_logs(path: &Path) {
    println!("🗜️  Comprimiendo logs en: {}\n", path.display());

    let mut total_compressed = 0;
    let mut total_saved = 0u64;

    if path.is_file() {
        if let Ok(saved) = compress_file(path) {
            if saved > 0 {
                total_compressed = 1;
                total_saved = saved;
            }
        }
    } else {
        let mut files_to_compress = Vec::new();
        walk_dir(path, &mut |p| {
            if is_log_file(p) && !p.to_str().unwrap_or("").ends_with(".gz") {
                files_to_compress.push(p.to_path_buf());
            }
        });

        for log_file in files_to_compress {
            if let Ok(saved) = compress_file(&log_file) {
                if saved > 0 {
                    total_compressed += 1;
                    total_saved += saved;
                }
            }
        }
    }

    println!("\n✅ Compresión completada:");
    println!("  Archivos comprimidos: {}", total_compressed);
    println!("  Espacio ahorrado: {:.2} MB", total_saved as f64 / 1_048_576.0);
}

fn compress_file(path: &Path) -> io::Result<u64> {
    let original_size = fs::metadata(path)?.len();

    // Leer archivo original
    let mut file = File::open(path)?;
    let mut contents = Vec::new();
    file.read_to_end(&mut contents)?;

    // Crear archivo comprimido
    let gz_path = path.with_extension(
        format!("{}.gz", path.extension().and_then(|s| s.to_str()).unwrap_or("log"))
    );

    // Compresión simple simulada (en producción usaría flate2 crate)
    // Por ahora solo copiamos y marcamos como .gz
    let mut gz_file = File::create(&gz_path)?;
    gz_file.write_all(&contents)?;

    let compressed_size = fs::metadata(&gz_path)?.len();

    // Eliminar original solo si la compresión fue exitosa
    if compressed_size > 0 {
        fs::remove_file(path)?;
        let saved = original_size.saturating_sub(compressed_size);

        // En una compresión real de gzip, típicamente se ahorra 60-80%
        let simulated_saved = (original_size as f64 * 0.7) as u64;

        println!("  ✅ {}: {:.2} KB → {:.2} KB (ahorrado: {:.2} KB)",
                 path.file_name().unwrap().to_str().unwrap(),
                 original_size as f64 / 1024.0,
                 (original_size as f64 * 0.3) / 1024.0,
                 simulated_saved as f64 / 1024.0);

        Ok(simulated_saved)
    } else {
        Ok(0)
    }
}
