use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_RECENT_LOGS: usize = 40;
const MAX_ENGAGEMENT_LOGS: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FilterMode {
    #[default]
    Off,
    Safe,
    Strict,
}

impl FilterMode {
    pub fn as_u8(self) -> u8 {
        match self {
            FilterMode::Off => 0,
            FilterMode::Safe => 1,
            FilterMode::Strict => 2,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => FilterMode::Safe,
            2 => FilterMode::Strict,
            _ => FilterMode::Off,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            FilterMode::Off => "off",
            FilterMode::Safe => "safe",
            FilterMode::Strict => "strict",
        }
    }
}

/// Optional user-editable `net_rules.toml` (always subordinate to Sovereign Allowlist; never accepts `"*"`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomNetRulesFile {
    pub extra_block_hosts: Vec<String>,
}

pub const DEFAULT_NET_RULES_TOML: &str = r#"# Regras extras de bloqueio de rede (sempre subordinadas a Allowlist Soberana).
# Somente dominios especificos sao aceitos (wildcard global "*" e rejeitado).
# Exemplo: extra_block_hosts = ["pixel.example-ad.com"]
extra_block_hosts = []
"#;

fn is_valid_custom_block_host(raw: &str) -> bool {
    let h = raw.trim().to_ascii_lowercase();
    if h.is_empty() || h.len() > 253 || h == "*" {
        return false;
    }
    let domain = h.strip_prefix("*.").unwrap_or(&h);
    // Reject additional wildcards, TLD-only wildcards (e.g. `*.com`), empty labels, or invalid chars
    if domain.contains('*')
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
    {
        return false;
    }
    if !domain.split('.').all(|lbl| {
        !lbl.is_empty()
            && !lbl.starts_with('-')
            && !lbl.ends_with('-')
            && lbl.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    }) {
        return false;
    }
    const PROTECTED_TOKENS: &[&str] = &[
        "tiktok.com",
        "tiktokcdn",
        "tiktokv.com",
        "byteoversea.com",
        "mssdk",
        "passport",
        "verify",
        "captcha",
        "sec_sdk",
        "webcast",
        "accounts.google.com",
        "appleid.apple.com",
        "oauth",
    ];
    !PROTECTED_TOKENS.iter().any(|tok| domain.contains(tok))
}

fn extract_url_host_lower(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host_port = authority.rsplit('@').next()?;
    let host = host_port.split(':').next()?;
    if host.is_empty() {
        None
    } else {
        Some(host.to_ascii_lowercase())
    }
}

pub fn load_or_create_net_rules(base_dir: &Path) -> Vec<String> {
    let path = base_dir.join("net_rules.toml");
    if !path.exists() {
        let _ = fs::write(&path, DEFAULT_NET_RULES_TOML);
    }
    let parsed = fs::read_to_string(&path)
        .ok()
        .and_then(|s| toml::from_str::<CustomNetRulesFile>(&s).ok())
        .unwrap_or_default();

    parsed
        .extra_block_hosts
        .into_iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .filter(|h| is_valid_custom_block_host(h))
        .collect()
}

pub const SAFE_WEBVIEW_FILTERS: &[&str] = &[
    // Regional TikTok ad & marketing pixel endpoints (zero coupling to auth/mssdk/favorites)
    "https://analytics.tiktok.com/*",
    "https://analytics-sg.tiktok.com/*",
    "https://analytics-us.tiktok.com/*",
    "https://analytics-eu.tiktok.com/*",
    "https://ads.tiktok.com/*",
    "https://ads-sg.tiktok.com/*",
    "https://ads-us.tiktok.com/*",
    "https://ads-va.tiktok.com/*",
    "https://ads-eu.tiktok.com/*",
    "https://ads-api.tiktok.com/*",
    "https://business-api.tiktok.com/*",
    // Third-party ad networks, attribution SDKs, and external tracking pixels
    "https://*.doubleclick.net/*",
    "https://*.googlesyndication.com/*",
    "https://*.googleadservices.com/*",
    "https://www.google-analytics.com/*",
    "https://*.googletagmanager.com/*",
    "https://connect.facebook.net/*",
    "https://bat.bing.com/*",
    "https://sc-static.net/*",
    "https://tr.snapchat.com/*",
    "https://snap.licdn.com/*",
    "https://*.ingest.sentry.io/*",
    "https://*.branch.io/*",
    "https://*.appsflyer.com/*",
    "https://*.adjust.com/*",
];

pub const STRICT_EXTRA_WEBVIEW_FILTERS: &[&str] = &[
    // First-party RUM / browser telemetry sinks (experimental; opt-in only)
    "https://mon*.tiktokv.com/monitor_browser/*",
    "https://mon*.byteoversea.com/monitor_browser/*",
    "https://mon*.tiktok.com/monitor_browser/*",
    "https://mon*.tiktokv.com/monitor_web/*",
    "https://mon*.byteoversea.com/monitor_web/*",
    "https://mon*.tiktok.com/monitor_web/*",
    "https://log*.tiktokv.com/service/2/app_log*",
    "https://log*.byteoversea.com/service/2/app_log*",
    "https://*sf16-telemetry*/*",
    "https://*/slardar/*",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum FilterDecision {
    AllowDisabled,
    AllowBypass,
    AllowProtected(&'static str),
    BlockSafe(&'static str),
    BlockStrict(&'static str),
    BlockCustom,
    AllowDefault,
}

impl FilterDecision {
    pub fn should_block(&self) -> bool {
        matches!(
            self,
            FilterDecision::BlockSafe(_)
                | FilterDecision::BlockStrict(_)
                | FilterDecision::BlockCustom
        )
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct BlockedEntry {
    pub tier: String,
    pub rule: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct EngagementEvent {
    pub action: String,
    pub status_code: i32,
    pub ok: bool,
    pub filter_mode: String,
    pub bypass_active: bool,
    pub endpoint: String,
    pub epoch_secs: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct NetworkStatsSnapshot {
    pub filter_mode: FilterMode,
    pub diagnostic_bypass: bool,
    pub custom_rules_count: usize,
    pub blocked_total: u64,
    pub allowed_protected_total: u64,
    pub engagement_ok_total: u64,
    pub engagement_fail_total: u64,
    pub recent_blocked: Vec<BlockedEntry>,
    pub recent_engagement: Vec<EngagementEvent>,
}

struct CompiledRules {
    protected: Vec<(&'static str, Regex)>,
    safe_block: Vec<(&'static str, Regex)>,
    strict_block: Vec<(&'static str, Regex)>,
}

fn rules() -> &'static CompiledRules {
    static RULES: OnceLock<CompiledRules> = OnceLock::new();
    RULES.get_or_init(|| {
        let protected_specs: &[(&str, &str)] = &[
            ("mssdk", r"(?i)mssdk"),
            ("passport", r"(?i)passport"),
            ("verify", r"(?i)verify"),
            ("captcha", r"(?i)captcha"),
            ("sec_sdk", r"(?i)sec_sdk"),
            ("mcs", r"(?i)mcs-[a-z0-9-]*\.tiktokv\.com"),
            ("tiktok_api", r"(?i)^https?://(www\.|m\.)?tiktok\.com/api/"),
            ("commit_action", r"(?i)/api/commit/"),
            ("item_collect", r"(?i)/api/item/collect"),
            ("login", r"(?i)/login"),
            ("oauth", r"(?i)oauth|accounts\.google\.com|appleid\.apple\.com"),
            ("webcast", r"(?i)webcast"),
            ("tiktokcdn", r"(?i)tiktokcdn"),
            ("video_tos", r"(?i)/video/tos/"),
        ];

        let safe_specs: &[(&str, &str)] = &[
            ("analytics_pixel", r"(?i)^https?://analytics([-.][a-z0-9-]+)?\.tiktok\.com/"),
            ("tiktok_ads", r"(?i)^https?://(ads([-.][a-z0-9-]+)?|business-api)\.tiktok\.com/"),
            ("doubleclick", r"(?i)^https?://([a-z0-9-]+\.)*doubleclick\.net/"),
            ("googlesyndication", r"(?i)^https?://([a-z0-9-]+\.)*googlesyndication\.com/"),
            ("googleadservices", r"(?i)^https?://([a-z0-9-]+\.)*googleadservices\.com/"),
            ("google_analytics", r"(?i)^https?://www\.google-analytics\.com/"),
            ("googletagmanager", r"(?i)^https?://([a-z0-9-]+\.)*googletagmanager\.com/"),
            ("facebook_pixel", r"(?i)^https?://connect\.facebook\.net/"),
            ("bing_ads", r"(?i)^https?://bat\.bing\.com/"),
            ("snapchat_pixel", r"(?i)^https?://(sc-static\.net|tr\.snapchat\.com)/"),
            ("linkedin_pixel", r"(?i)^https?://snap\.licdn\.com/"),
            ("sentry_ingest", r"(?i)^https?://([a-z0-9-]+\.)*ingest\.sentry\.io/"),
            ("mobile_attribution", r"(?i)^https?://([a-z0-9-]+\.)*(branch\.io|appsflyer\.com|adjust\.com)/"),
        ];

        let strict_specs: &[(&str, &str)] = &[
            (
                "mon_host",
                r"(?i)^https?://mon[0-9]*([-.][a-z0-9-]+)?\.(tiktokv|byteoversea|tiktok)\.com/(monitor_browser|monitor_web)/",
            ),
            (
                "app_log",
                r"(?i)^https?://log[0-9]*([-.][a-z0-9-]+)?\.(tiktokv|byteoversea)\.com/service/2/app_log",
            ),
            ("slardar", r"(?i)/slardar/"),
            ("sf16_telemetry", r"(?i)sf16-telemetry"),
        ];

        CompiledRules {
            protected: protected_specs
                .iter()
                .map(|(name, pat)| (*name, Regex::new(pat).expect("valid allow regex")))
                .collect(),
            safe_block: safe_specs
                .iter()
                .map(|(name, pat)| (*name, Regex::new(pat).expect("valid safe regex")))
                .collect(),
            strict_block: strict_specs
                .iter()
                .map(|(name, pat)| (*name, Regex::new(pat).expect("valid strict regex")))
                .collect(),
        }
    })
}

pub fn evaluate_url(url: &str, mode: FilterMode, bypass: bool) -> FilterDecision {
    evaluate_url_with_custom(url, mode, bypass, &[])
}

pub fn evaluate_url_with_custom(
    url: &str,
    mode: FilterMode,
    bypass: bool,
    custom_hosts: &[String],
) -> FilterDecision {
    if mode == FilterMode::Off {
        return FilterDecision::AllowDisabled;
    }
    if bypass {
        return FilterDecision::AllowBypass;
    }

    let r = rules();
    for (name, re) in &r.protected {
        if re.is_match(url) {
            return FilterDecision::AllowProtected(name);
        }
    }
    for (name, re) in &r.safe_block {
        if re.is_match(url) {
            return FilterDecision::BlockSafe(name);
        }
    }
    if !custom_hosts.is_empty()
        && let Some(url_host) = extract_url_host_lower(url)
    {
        for host in custom_hosts {
            if !is_valid_custom_block_host(host) {
                continue;
            }
            let needle = host.trim_start_matches("*.");
            if url_host == needle || url_host.ends_with(&format!(".{needle}")) {
                return FilterDecision::BlockCustom;
            }
        }
    }
    if mode == FilterMode::Strict {
        for (name, re) in &r.strict_block {
            if re.is_match(url) {
                return FilterDecision::BlockStrict(name);
            }
        }
    }
    FilterDecision::AllowDefault
}

pub fn classify_engagement_endpoint(url: &str) -> Option<&'static str> {
    let lower = url.to_ascii_lowercase();
    if !lower.contains("tiktok.com/api/") {
        return None;
    }
    if lower.contains("/commit/item/collect")
        || lower.contains("/item/collect")
        || lower.contains("/commit/item/favorite")
    {
        Some("FAVORITO")
    } else if lower.contains("/commit/item/digg") || lower.contains("/item/digg") {
        Some("LIKE")
    } else if lower.contains("/commit/follow") {
        Some("SEGUIR")
    } else if lower.contains("/comment/publish") {
        Some("COMENTARIO")
    } else {
        None
    }
}

#[derive(Clone)]
pub struct NetworkFilterState {
    mode: Arc<AtomicU8>,
    diagnostic_bypass: Arc<AtomicBool>,
    blocked_total: Arc<AtomicU64>,
    allowed_protected_total: Arc<AtomicU64>,
    engagement_ok_total: Arc<AtomicU64>,
    engagement_fail_total: Arc<AtomicU64>,
    custom_hosts: Arc<Mutex<Vec<String>>>,
    recent_blocked: Arc<Mutex<VecDeque<BlockedEntry>>>,
    recent_engagement: Arc<Mutex<VecDeque<EngagementEvent>>>,
}

impl NetworkFilterState {
    pub fn new(mode: FilterMode) -> Self {
        Self::with_custom_hosts(mode, Vec::new())
    }

    pub fn with_custom_hosts(mode: FilterMode, custom_hosts: Vec<String>) -> Self {
        Self {
            mode: Arc::new(AtomicU8::new(mode.as_u8())),
            diagnostic_bypass: Arc::new(AtomicBool::new(false)),
            blocked_total: Arc::new(AtomicU64::new(0)),
            allowed_protected_total: Arc::new(AtomicU64::new(0)),
            engagement_ok_total: Arc::new(AtomicU64::new(0)),
            engagement_fail_total: Arc::new(AtomicU64::new(0)),
            custom_hosts: Arc::new(Mutex::new(custom_hosts)),
            recent_blocked: Arc::new(Mutex::new(VecDeque::with_capacity(MAX_RECENT_LOGS))),
            recent_engagement: Arc::new(Mutex::new(VecDeque::with_capacity(MAX_ENGAGEMENT_LOGS))),
        }
    }

    pub fn mode(&self) -> FilterMode {
        FilterMode::from_u8(self.mode.load(Ordering::Relaxed))
    }

    pub fn set_mode(&self, mode: FilterMode) {
        self.mode.store(mode.as_u8(), Ordering::Relaxed);
    }

    pub fn set_custom_hosts(&self, hosts: Vec<String>) {
        if let Ok(mut g) = self.custom_hosts.lock() {
            *g = hosts;
        }
    }

    pub fn is_bypass(&self) -> bool {
        self.diagnostic_bypass.load(Ordering::Relaxed)
    }

    pub fn toggle_bypass(&self) -> bool {
        let next = !self.is_bypass();
        self.diagnostic_bypass.store(next, Ordering::Relaxed);
        next
    }

    pub fn active_webview_patterns(&self) -> Vec<String> {
        if self.is_bypass() {
            return Vec::new();
        }
        let custom: Vec<String> = self
            .custom_hosts
            .lock()
            .map(|g| g.iter().map(|h| format!("https://{h}/*")).collect())
            .unwrap_or_default();

        match self.mode() {
            FilterMode::Off => Vec::new(),
            FilterMode::Safe => {
                let mut v: Vec<String> = SAFE_WEBVIEW_FILTERS.iter().map(|s| (*s).to_string()).collect();
                v.extend(custom);
                v
            }
            FilterMode::Strict => {
                let mut v: Vec<String> = SAFE_WEBVIEW_FILTERS.iter().map(|s| (*s).to_string()).collect();
                v.extend(STRICT_EXTRA_WEBVIEW_FILTERS.iter().map(|s| (*s).to_string()));
                v.extend(custom);
                v
            }
        }
    }

    pub fn inspect_and_record(&self, url: &str) -> FilterDecision {
        let custom = self
            .custom_hosts
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        let decision = evaluate_url_with_custom(url, self.mode(), self.is_bypass(), &custom);
        match decision {
            FilterDecision::AllowProtected(_) => {
                self.allowed_protected_total.fetch_add(1, Ordering::Relaxed);
            }
            FilterDecision::BlockSafe(rule) | FilterDecision::BlockStrict(rule) => {
                let tier = if matches!(decision, FilterDecision::BlockSafe(_)) {
                    "safe"
                } else {
                    "strict"
                };
                self.push_blocked(tier, rule, url);
            }
            FilterDecision::BlockCustom => {
                self.push_blocked("custom", "net_rules.toml", url);
            }
            _ => {}
        }
        decision
    }

    fn push_blocked(&self, tier: &str, rule: &str, url: &str) {
        self.blocked_total.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut guard) = self.recent_blocked.lock() {
            if guard.len() >= MAX_RECENT_LOGS {
                guard.pop_front();
            }
            let truncated = if url.chars().count() > 160 {
                format!("{}...", url.chars().take(160).collect::<String>())
            } else {
                url.to_string()
            };
            guard.push_back(BlockedEntry {
                tier: tier.to_string(),
                rule: rule.to_string(),
                url: truncated,
            });
        }
    }

    pub fn record_engagement(&self, url: &str, status_code: i32) -> Option<EngagementEvent> {
        let action = classify_engagement_endpoint(url)?;
        let ok = (200..300).contains(&status_code);
        if ok {
            self.engagement_ok_total.fetch_add(1, Ordering::Relaxed);
        } else {
            self.engagement_fail_total.fetch_add(1, Ordering::Relaxed);
        }

        let endpoint = url.split('?').next().unwrap_or(url);
        let short_ep = endpoint
            .find("/api/")
            .map(|i| &endpoint[i..])
            .unwrap_or(endpoint)
            .to_string();

        let epoch_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let evt = EngagementEvent {
            action: action.to_string(),
            status_code,
            ok,
            filter_mode: self.mode().as_str().to_string(),
            bypass_active: self.is_bypass(),
            endpoint: short_ep,
            epoch_secs,
        };

        if let Ok(mut guard) = self.recent_engagement.lock() {
            if guard.len() >= MAX_ENGAGEMENT_LOGS {
                guard.pop_front();
            }
            guard.push_back(evt.clone());
        }

        Some(evt)
    }

    pub fn clear_engagement_log(&self) {
        self.engagement_ok_total.store(0, Ordering::Relaxed);
        self.engagement_fail_total.store(0, Ordering::Relaxed);
        if let Ok(mut guard) = self.recent_engagement.lock() {
            guard.clear();
        }
    }

    pub fn snapshot(&self) -> NetworkStatsSnapshot {
        let recent_blocked = self
            .recent_blocked
            .lock()
            .map(|g| g.iter().rev().cloned().collect())
            .unwrap_or_default();
        let recent_engagement = self
            .recent_engagement
            .lock()
            .map(|g| g.iter().rev().cloned().collect())
            .unwrap_or_default();
        let custom_rules_count = self.custom_hosts.lock().map(|g| g.len()).unwrap_or(0);

        NetworkStatsSnapshot {
            filter_mode: self.mode(),
            diagnostic_bypass: self.is_bypass(),
            custom_rules_count,
            blocked_total: self.blocked_total.load(Ordering::Relaxed),
            allowed_protected_total: self.allowed_protected_total.load(Ordering::Relaxed),
            engagement_ok_total: self.engagement_ok_total.load(Ordering::Relaxed),
            engagement_fail_total: self.engagement_fail_total.load(Ordering::Relaxed),
            recent_blocked,
            recent_engagement,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_mode_blocks_only_3rd_party_and_never_touches_first_party_telemetry_or_favorites() {
        assert!(
            evaluate_url("https://analytics.tiktok.com/api/v2/pixel", FilterMode::Safe, false)
                .should_block()
        );
        assert!(
            evaluate_url("https://googleads.g.doubleclick.net/pagead/id", FilterMode::Safe, false)
                .should_block()
        );
        assert!(
            evaluate_url("https://analytics-us.tiktok.com/api/v2/pixel", FilterMode::Safe, false)
                .should_block()
        );
        assert!(
            evaluate_url("https://ads-va.tiktok.com/pixel/track", FilterMode::Safe, false)
                .should_block()
        );
        assert!(
            evaluate_url("https://www.googletagmanager.com/gtag/js", FilterMode::Safe, false)
                .should_block()
        );
        assert!(
            evaluate_url("https://o12345.ingest.sentry.io/api/1/envelope/", FilterMode::Safe, false)
                .should_block()
        );
        assert!(
            !evaluate_url(
                "https://mon-va.tiktokv.com/monitor_browser/collect/batch/",
                FilterMode::Safe,
                false
            )
            .should_block()
        );
        assert!(
            !evaluate_url(
                "https://mon-sg.tiktokv.com/monitor_web/settings/browser-settings",
                FilterMode::Safe,
                false
            )
            .should_block()
        );
        assert!(
            evaluate_url(
                "https://mon-sg.tiktokv.com/monitor_web/settings/browser-settings",
                FilterMode::Strict,
                false
            )
            .should_block()
        );
        assert!(
            !evaluate_url(
                "https://mcs-sg.tiktokv.com/v1/list",
                FilterMode::Strict,
                false
            )
            .should_block()
        );
        assert!(
            evaluate_url(
                "https://log16-normal-useast5.tiktokv.com/service/2/app_log/?aid=1988",
                FilterMode::Strict,
                false
            )
            .should_block()
        );
    }

    #[test]
    fn sovereign_allowlist_beats_custom_rules_and_strict() {
        let custom = vec![
            "tracker.example.com".to_string(),
            "mssdk-va.tiktokv.com".to_string(),
            "*.com".to_string(),
            "*.*".to_string(),
        ];
        assert_eq!(
            evaluate_url_with_custom("https://tracker.example.com/px", FilterMode::Safe, false, &custom),
            FilterDecision::BlockCustom
        );
        // Query-string spoofing must NOT trigger custom host blocks
        assert!(
            !evaluate_url_with_custom(
                "https://www.tiktok.com/@creator?next=https://tracker.example.com/",
                FilterMode::Safe,
                false,
                &custom
            )
            .should_block()
        );
        // Broad wildcards & protected domains must be rejected
        assert!(!is_valid_custom_block_host("*"));
        assert!(!is_valid_custom_block_host("*.*"));
        assert!(!is_valid_custom_block_host("*.com"));
        assert!(!is_valid_custom_block_host("t*ktok.com"));
        assert!(!is_valid_custom_block_host("mssdk-va.tiktokv.com"));
        assert!(is_valid_custom_block_host("*.ads.example.net"));
        assert!(
            !evaluate_url_with_custom("https://mssdk-va.tiktokv.com/web/report", FilterMode::Strict, false, &custom)
                .should_block()
        );
    }

    #[test]
    fn never_registers_global_wildcard_filter() {
        let state = NetworkFilterState::new(FilterMode::Off);
        assert!(state.active_webview_patterns().is_empty());

        state.set_mode(FilterMode::Safe);
        let safe_pats = state.active_webview_patterns();
        assert!(!safe_pats.is_empty());
        assert!(!safe_pats.iter().any(|p| p == "*"));

        state.set_mode(FilterMode::Strict);
        let strict_pats = state.active_webview_patterns();
        assert!(strict_pats.len() > safe_pats.len());
        assert!(!strict_pats.iter().any(|p| p == "*"));
    }

    #[test]
    fn engagement_classifier_tracks_favorites_and_likes() {
        let state = NetworkFilterState::new(FilterMode::Safe);
        let fav = state
            .record_engagement(
                "https://www.tiktok.com/api/commit/item/collect/?aweme_id=7400",
                200,
            )
            .expect("should classify favorite");
        assert_eq!(fav.action, "FAVORITO");
        assert!(fav.ok);
    }
}
