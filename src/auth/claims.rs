use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct EntraClaims {
    pub tid: String,
    pub oid: String,
    pub exp: u64,
    #[serde(default)]
    pub nbf: Option<u64>,
    #[serde(default)]
    pub roles: Vec<String>,
    #[serde(default)]
    pub azp: Option<String>,
    #[serde(default)]
    pub appid: Option<String>,
    #[serde(default)]
    pub ver: Option<String>,
    #[serde(default)]
    pub sub: Option<String>,
}

impl EntraClaims {
    pub fn has_role(&self, role: &str) -> bool {
        self.roles.iter().any(|candidate| candidate == role)
    }

    pub fn client_id(&self) -> Option<&str> {
        self.azp.as_deref().or(self.appid.as_deref())
    }
}
