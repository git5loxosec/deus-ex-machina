pub struct SafetyFilter;

const ELEVATION: &[&str] = &["sudo", "su", "doas", "tsu"];
const WRAPPERS: &[&str] = &[
    "env", "command", "nohup", "time", "exec", "xargs", "nice", "builtin", "{", "!", "then", "do",
    "else", "if", "while", "until",
];
const ROOT_LIKE_TARGETS: &[&str] = &[
    "/", "/*", "~", "~/", "~/*", "$HOME", "$HOME/", "$HOME/*", "${HOME}", "$PREFIX", "*", ".", "..",
];
impl SafetyFilter {
    fn segments(cmd: &str) -> Vec<String> {
        cmd.replace("&&", ";")
            .replace("||", ";")
            .split([';', '|', '&', '\n', '(', ')', '`'])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    }

    fn command_words(segment: &str) -> Vec<&str> {
        let words: Vec<&str> = segment.split_whitespace().collect();
        let mut start = 0;
        while start < words.len() {
            let w = words[start];
            let is_assign = w.contains('=')
                && w.chars()
                    .next()
                    .map(|c| c.is_alphabetic() || c == '_')
                    .unwrap_or(false);
            if is_assign || WRAPPERS.contains(&w) {
                start += 1;
            } else {
                break;
            }
        }
        words[start..].to_vec()
    }

    fn rm_is_catastrophic(words: &[&str]) -> bool {
        let mut recursive = false;
        let mut targets: Vec<&str> = Vec::new();
        for w in words.iter().skip(1) {
            let t: &str = w;
            if t == "--no-preserve-root" {
                return true;
            }
            if t == "--recursive" {
                recursive = true;
            } else if t.starts_with("--") {
                continue;
            } else if t.starts_with('-') && t.len() > 1 {
                if t.contains('r') || t.contains('R') {
                    recursive = true;
                }
            } else {
                targets.push(t.trim_matches(|c: char| c == '"' || c == '\''));
            }
        }
        recursive && targets.iter().any(|t| ROOT_LIKE_TARGETS.contains(t))
    }

    pub fn check_and_sanitize(command: &str) -> Result<String, String> {
        let trimmed = command.trim();
        if trimmed.len() > 8192
            || trimmed.chars().any(|c| {
                (c.is_control() && !matches!(c, '\n' | '\t'))
                    || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
        {
            return Err("Comando no válido o demasiado largo".into());
        }
        if trimmed.is_empty() {
            return Err("Comando vacio.".to_string());
        }

        let compact: String = trimmed.split_whitespace().collect::<Vec<&str>>().join(" ");
        if compact.contains(":(){ :|:& };:") || compact.contains(":(){:|:&};:") {
            return Err("Accion Critica Bloqueada: fork bomb detectada.".to_string());
        }
        if compact.contains("> /dev/sd")
            || compact.contains(">/dev/sd")
            || compact.contains("/dev/block/")
        {
            return Err(
                "Accion Critica Bloqueada: escritura directa sobre dispositivo de bloque."
                    .to_string(),
            );
        }

        for seg in Self::segments(trimmed) {
            let words = Self::command_words(&seg);
            let first: &str = match words.first() {
                Some(w) => w,
                None => continue,
            };

            let first = first
                .trim_matches(['\'', '"'])
                .rsplit('/')
                .next()
                .unwrap_or_default();
            if ELEVATION.contains(&first) {
                return Err("Error de Seguridad: Elevacion de privilegios (sudo/su) rechazada. Termux opera sin acceso root por defecto.".to_string());
            }
            if first == "rm" && Self::rm_is_catastrophic(&words) {
                return Err(
                    "Accion Critica Bloqueada: borrado recursivo sobre una ruta raiz/HOME."
                        .to_string(),
                );
            }
            if first.starts_with("mkfs") || first == "mke2fs" {
                return Err(
                    "Accion Critica Bloqueada: formateo de sistema de archivos.".to_string()
                );
            }
            if first == "dd" && words.iter().any(|w| w.starts_with("of=/dev/")) {
                return Err("Accion Critica Bloqueada: dd hacia dispositivo.".to_string());
            }
        }

        Ok(trimmed.to_string())
    }
}
