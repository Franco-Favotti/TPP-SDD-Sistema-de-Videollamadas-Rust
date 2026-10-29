use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufRead};
use std::path::Path;

// Mantenemos el Enum interno, pero ya no necesitas exponerlo tanto
#[derive(Debug, Clone)]
pub enum ConfigValue {
    Text(String),
    Number(i32),
    Flag(bool),
}

// Struct Wrapper: Esto actúa como tu objeto de "Properties" en Java
pub struct Config {
    map: HashMap<String, ConfigValue>,
}

impl Config {
    /// Carga el archivo y devuelve una instancia de Config
    pub fn load(file_path: &str) -> Self {
        let path = Path::new(file_path);

        if let Ok(file) = File::open(path) {
            let reader = io::BufReader::new(file);
            let contents: Vec<String> = reader.lines().map_while(Result::ok).collect();
            Self::parse(&contents.join("\n"))
        } else {
            // Si falla, retornamos un mapa vacío, los defaults se aplicarán en los getters
            eprintln!(
                "Warning: No se encontró el archivo {}, se usarán valores por defecto.",
                file_path
            );
            Config {
                map: HashMap::new(),
            }
        }
    }

    /// Parsea el contenido de un archivo de configuración (`clave: valor` por línea)
    pub fn parse(contents: &str) -> Self {
        let mut config_map = HashMap::new();

        for line in contents.lines() {
            if line.trim().is_empty() || line.trim().starts_with('#') {
                continue;
            }

            if let Some((key, value)) = line.split_once(':') {
                let clean_key = key.trim().to_string();
                let clean_value = value.trim();

                let parsed_value = if let Ok(int_val) = clean_value.parse::<i32>() {
                    ConfigValue::Number(int_val)
                } else if let Ok(bool_val) = clean_value.parse::<bool>() {
                    ConfigValue::Flag(bool_val)
                } else {
                    ConfigValue::Text(clean_value.to_string())
                };

                config_map.insert(clean_key, parsed_value);
            }
        }

        Config { map: config_map }
    }

    /// Obtiene el valor crudo de una clave, para distinguir una clave ausente de una de otro tipo
    pub fn get_value(&self, key: &str) -> Option<&ConfigValue> {
        self.map.get(key)
    }

    /// Obtiene un entero, o devuelve el default si no existe o es otro tipo
    pub fn get_int(&self, key: &str, default: i32) -> i32 {
        match self.map.get(key) {
            Some(ConfigValue::Number(n)) => *n,
            _ => default,
        }
    }

    /// Obtiene un booleano, o devuelve el default
    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        match self.map.get(key) {
            Some(ConfigValue::Flag(b)) => *b,
            _ => default,
        }
    }

    /// Obtiene un String, o devuelve el default
    pub fn get_string(&self, key: &str, default: &str) -> String {
        match self.map.get(key) {
            Some(ConfigValue::Text(s)) => s.clone(),
            _ => default.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_parse_lee_enteros_booleanos_y_texto() {
        let config = Config::parse(
            "# comentario\n\nvideo_fps: 30\nlog_enabled: true\nserver_address: 10.0.0.1:8080\n",
        );

        assert_eq!(config.get_int("video_fps", 0), 30);
        assert!(config.get_bool("log_enabled", false));
        assert_eq!(config.get_string("server_address", ""), "10.0.0.1:8080");
        assert!(matches!(
            config.get_value("video_fps"),
            Some(ConfigValue::Number(30))
        ));
        assert!(matches!(
            config.get_value("server_address"),
            Some(ConfigValue::Text(_))
        ));
        assert!(config.get_value("falta").is_none());
        assert_eq!(config.get_int("falta", 7), 7);
    }

    #[test]
    fn config_load_lee_el_archivo_y_tolera_que_falte() {
        let path =
            std::env::temp_dir().join(format!("roomrtc_config_load_{}.config", std::process::id()));
        std::fs::write(&path, "video_fps: 25\nquality_stale_secs: 7\n")
            .expect("se puede escribir en el directorio temporal");
        let config = Config::load(path.to_str().expect("ruta temporal en UTF-8"));
        std::fs::remove_file(&path).expect("se puede borrar el archivo temporal");

        assert_eq!(config.get_int("video_fps", 0), 25);
        assert_eq!(config.get_int("quality_stale_secs", 0), 7);

        // Un archivo que no existe da una config vacía: cada getter usa su default.
        let faltante = Config::load(path.to_str().expect("ruta temporal en UTF-8"));
        assert!(faltante.get_value("video_fps").is_none());
        assert_eq!(faltante.get_int("video_fps", 30), 30);
    }
}
