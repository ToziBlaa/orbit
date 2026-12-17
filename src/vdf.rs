//! Lecteur minimal du format texte de Valve (KeyValues), utilisé par Steam.

#[derive(Debug, Clone)]
pub enum Vdf {
    Str(String),
    Map(Vec<(String, Vdf)>),
}

impl Vdf {
    /// Valeur d'une clé (insensible à la casse), si on est dans une table.
    pub fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Map(v) => v.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v),
            _ => None,
        }
    }

    /// Descend par une suite de clés.
    pub fn path(&self, keys: &[&str]) -> Option<&Vdf> {
        let mut cur = self;
        for k in keys {
            cur = cur.get(k)?;
        }
        Some(cur)
    }

    pub fn str(&self) -> Option<&str> {
        match self {
            Vdf::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn entries(&self) -> &[(String, Vdf)] {
        match self {
            Vdf::Map(v) => v,
            _ => &[],
        }
    }
}

enum Tok {
    Str(String),
    Open,
    Close,
}

fn tokenize(text: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut it = text.chars().peekable();
    while let Some(&c) = it.peek() {
        match c {
            '{' => {
                out.push(Tok::Open);
                it.next();
            }
            '}' => {
                out.push(Tok::Close);
                it.next();
            }
            '"' => {
                it.next();
                let mut s = String::new();
                while let Some(c) = it.next() {
                    match c {
                        '"' => break,
                        '\\' => match it.next() {
                            Some('n') => s.push('\n'),
                            Some('t') => s.push('\t'),
                            Some(o) => s.push(o),
                            None => break,
                        },
                        o => s.push(o),
                    }
                }
                out.push(Tok::Str(s));
            }
            '/' => {
                // commentaire de ligne
                it.next();
                if it.peek() == Some(&'/') {
                    while let Some(&c) = it.peek() {
                        if c == '\n' {
                            break;
                        }
                        it.next();
                    }
                }
            }
            _ => {
                it.next();
            }
        }
    }
    out
}

fn parse_map(toks: &[Tok], pos: &mut usize) -> Vec<(String, Vdf)> {
    let mut items = Vec::new();
    while *pos < toks.len() {
        match &toks[*pos] {
            Tok::Close => {
                *pos += 1;
                break;
            }
            Tok::Str(key) => {
                *pos += 1;
                match toks.get(*pos) {
                    Some(Tok::Str(v)) => {
                        items.push((key.clone(), Vdf::Str(v.clone())));
                        *pos += 1;
                    }
                    Some(Tok::Open) => {
                        *pos += 1;
                        let sub = parse_map(toks, pos);
                        items.push((key.clone(), Vdf::Map(sub)));
                    }
                    _ => break,
                }
            }
            Tok::Open => {
                *pos += 1;
            }
        }
    }
    items
}

pub fn parse(text: &str) -> Vdf {
    let toks = tokenize(text);
    let mut pos = 0;
    Vdf::Map(parse_map(&toks, &mut pos))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_une_table_imbriquee() {
        let v = parse("\"AppState\"\n{\n\t\"appid\"\t\"284160\"\n\t\"name\" \"BeamNG.drive\"\n\t\"x\" { \"y\" \"C:\\\\Jeux\" }\n}");
        assert_eq!(v.path(&["AppState", "appid"]).and_then(|v| v.str()), Some("284160"));
        assert_eq!(v.path(&["appstate", "x", "y"]).and_then(|v| v.str()), Some("C:\\Jeux"));
    }
}
