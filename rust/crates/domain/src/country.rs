use serde::{Deserialize, Serialize};

/// Countries the application supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Country {
    Ni,
    Gt,
    Hn,
}

impl Country {
    pub fn code(&self) -> &'static str {
        match self {
            Country::Ni => "NI",
            Country::Gt => "GT",
            Country::Hn => "HN",
        }
    }
}

impl std::fmt::Display for Country {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}
