use pandora_core::vault::model::Login;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Brand {
    Github,
    Gitlab,
    Bitbucket,
    Google,
    Apple,
    Microsoft,
    Amazon,
    Aws,
    Netflix,
    Spotify,
    Discord,
    Slack,
    Twitch,
    Youtube,
    X,
    Instagram,
    Facebook,
    Linkedin,
    Telegram,
    Whatsapp,
    Dropbox,
    Drive,
    Onedrive,
    Protonmail,
    Paypal,
    Steam,
    Reddit,
    Cloudflare,
    Ebay,
    Shopify,
    Zoom,
    Stripe,
}

impl Brand {
    pub const ALL: [Brand; 32] = [
        Brand::Github,
        Brand::Gitlab,
        Brand::Bitbucket,
        Brand::Google,
        Brand::Apple,
        Brand::Microsoft,
        Brand::Amazon,
        Brand::Aws,
        Brand::Netflix,
        Brand::Spotify,
        Brand::Discord,
        Brand::Slack,
        Brand::Twitch,
        Brand::Youtube,
        Brand::X,
        Brand::Instagram,
        Brand::Facebook,
        Brand::Linkedin,
        Brand::Telegram,
        Brand::Whatsapp,
        Brand::Dropbox,
        Brand::Drive,
        Brand::Onedrive,
        Brand::Protonmail,
        Brand::Paypal,
        Brand::Steam,
        Brand::Reddit,
        Brand::Cloudflare,
        Brand::Ebay,
        Brand::Shopify,
        Brand::Zoom,
        Brand::Stripe,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Brand::Github => "github",
            Brand::Gitlab => "gitlab",
            Brand::Bitbucket => "bitbucket",
            Brand::Google => "google",
            Brand::Apple => "apple",
            Brand::Microsoft => "microsoft",
            Brand::Amazon => "amazon",
            Brand::Aws => "amazonaws",
            Brand::Netflix => "netflix",
            Brand::Spotify => "spotify",
            Brand::Discord => "discord",
            Brand::Slack => "slack",
            Brand::Twitch => "twitch",
            Brand::Youtube => "youtube",
            Brand::X => "x",
            Brand::Instagram => "instagram",
            Brand::Facebook => "facebook",
            Brand::Linkedin => "linkedin",
            Brand::Telegram => "telegram",
            Brand::Whatsapp => "whatsapp",
            Brand::Dropbox => "dropbox",
            Brand::Drive => "googledrive",
            Brand::Onedrive => "microsoftonedrive",
            Brand::Protonmail => "protonmail",
            Brand::Paypal => "paypal",
            Brand::Steam => "steam",
            Brand::Reddit => "reddit",
            Brand::Cloudflare => "cloudflare",
            Brand::Ebay => "ebay",
            Brand::Shopify => "shopify",
            Brand::Zoom => "zoom",
            Brand::Stripe => "stripe",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Brand::Github => "GitHub",
            Brand::Gitlab => "GitLab",
            Brand::Bitbucket => "Bitbucket",
            Brand::Google => "Google",
            Brand::Apple => "Apple",
            Brand::Microsoft => "Microsoft",
            Brand::Amazon => "Amazon",
            Brand::Aws => "AWS",
            Brand::Netflix => "Netflix",
            Brand::Spotify => "Spotify",
            Brand::Discord => "Discord",
            Brand::Slack => "Slack",
            Brand::Twitch => "Twitch",
            Brand::Youtube => "YouTube",
            Brand::X => "X (Twitter)",
            Brand::Instagram => "Instagram",
            Brand::Facebook => "Facebook",
            Brand::Linkedin => "LinkedIn",
            Brand::Telegram => "Telegram",
            Brand::Whatsapp => "WhatsApp",
            Brand::Dropbox => "Dropbox",
            Brand::Drive => "Google Drive",
            Brand::Onedrive => "OneDrive",
            Brand::Protonmail => "ProtonMail",
            Brand::Paypal => "PayPal",
            Brand::Steam => "Steam",
            Brand::Reddit => "Reddit",
            Brand::Cloudflare => "Cloudflare",
            Brand::Ebay => "eBay",
            Brand::Shopify => "Shopify",
            Brand::Zoom => "Zoom",
            Brand::Stripe => "Stripe",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Brand> {
        Self::ALL.into_iter().find(|b| b.slug() == slug)
    }

    pub fn png(self) -> &'static [u8] {
        use Brand::*;
        match self {
            Github => include_bytes!("../../../assets/icons/brands/github.png"),
            Gitlab => include_bytes!("../../../assets/icons/brands/gitlab.png"),
            Bitbucket => include_bytes!("../../../assets/icons/brands/bitbucket.png"),
            Google => include_bytes!("../../../assets/icons/brands/google.png"),
            Apple => include_bytes!("../../../assets/icons/brands/apple.png"),
            Microsoft => include_bytes!("../../../assets/icons/brands/microsoft.png"),
            Amazon => include_bytes!("../../../assets/icons/brands/amazon.png"),
            Aws => include_bytes!("../../../assets/icons/brands/amazonaws.png"),
            Netflix => include_bytes!("../../../assets/icons/brands/netflix.png"),
            Spotify => include_bytes!("../../../assets/icons/brands/spotify.png"),
            Discord => include_bytes!("../../../assets/icons/brands/discord.png"),
            Slack => include_bytes!("../../../assets/icons/brands/slack.png"),
            Twitch => include_bytes!("../../../assets/icons/brands/twitch.png"),
            Youtube => include_bytes!("../../../assets/icons/brands/youtube.png"),
            X => include_bytes!("../../../assets/icons/brands/x.png"),
            Instagram => include_bytes!("../../../assets/icons/brands/instagram.png"),
            Facebook => include_bytes!("../../../assets/icons/brands/facebook.png"),
            Linkedin => include_bytes!("../../../assets/icons/brands/linkedin.png"),
            Telegram => include_bytes!("../../../assets/icons/brands/telegram.png"),
            Whatsapp => include_bytes!("../../../assets/icons/brands/whatsapp.png"),
            Dropbox => include_bytes!("../../../assets/icons/brands/dropbox.png"),
            Drive => include_bytes!("../../../assets/icons/brands/googledrive.png"),
            Onedrive => include_bytes!("../../../assets/icons/brands/microsoftonedrive.png"),
            Protonmail => include_bytes!("../../../assets/icons/brands/protonmail.png"),
            Paypal => include_bytes!("../../../assets/icons/brands/paypal.png"),
            Steam => include_bytes!("../../../assets/icons/brands/steam.png"),
            Reddit => include_bytes!("../../../assets/icons/brands/reddit.png"),
            Cloudflare => include_bytes!("../../../assets/icons/brands/cloudflare.png"),
            Ebay => include_bytes!("../../../assets/icons/brands/ebay.png"),
            Shopify => include_bytes!("../../../assets/icons/brands/shopify.png"),
            Zoom => include_bytes!("../../../assets/icons/brands/zoom.png"),
            Stripe => include_bytes!("../../../assets/icons/brands/stripe.png"),
        }
    }
}

pub fn brand_for_url(url: &str) -> Option<Brand> {
    let host = url
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .split(['/', ':'])
        .next()
        .unwrap_or("")
        .trim_start_matches("www.");
    let m = |suffix: &str| host_is(host, suffix);
    if m("drive.google.com") {
        return Some(Brand::Drive);
    }
    if m("onedrive.live.com") {
        return Some(Brand::Onedrive);
    }
    if m("github.com") {
        return Some(Brand::Github);
    }
    if m("gitlab.com") {
        return Some(Brand::Gitlab);
    }
    if m("bitbucket.org") {
        return Some(Brand::Bitbucket);
    }
    if m("google.com") || m("gmail.com") {
        return Some(Brand::Google);
    }
    if m("apple.com") || m("icloud.com") {
        return Some(Brand::Apple);
    }
    if m("microsoft.com") || m("live.com") || m("outlook.com") || m("office.com") {
        return Some(Brand::Microsoft);
    }
    if m("amazonaws.com") || m("aws.amazon.com") || m("cloudfront.net") {
        return Some(Brand::Aws);
    }
    if contains_ascii_ci(host.as_bytes(), b"amazon.") {
        return Some(Brand::Amazon);
    }
    if m("netflix.com") {
        return Some(Brand::Netflix);
    }
    if m("spotify.com") {
        return Some(Brand::Spotify);
    }
    if m("discord.com") || m("discord.gg") {
        return Some(Brand::Discord);
    }
    if m("slack.com") {
        return Some(Brand::Slack);
    }
    if m("twitch.tv") {
        return Some(Brand::Twitch);
    }
    if m("youtube.com") {
        return Some(Brand::Youtube);
    }
    if m("twitter.com") || m("x.com") {
        return Some(Brand::X);
    }
    if m("instagram.com") {
        return Some(Brand::Instagram);
    }
    if m("facebook.com") || m("fb.com") {
        return Some(Brand::Facebook);
    }
    if m("linkedin.com") {
        return Some(Brand::Linkedin);
    }
    if m("telegram.org") || m("t.me") {
        return Some(Brand::Telegram);
    }
    if m("whatsapp.com") {
        return Some(Brand::Whatsapp);
    }
    if m("dropbox.com") {
        return Some(Brand::Dropbox);
    }
    if m("proton.me") || m("protonmail.com") {
        return Some(Brand::Protonmail);
    }
    if m("paypal.com") {
        return Some(Brand::Paypal);
    }
    if m("steamcommunity.com") || m("store.steampowered.com") {
        return Some(Brand::Steam);
    }
    if m("reddit.com") {
        return Some(Brand::Reddit);
    }
    if m("cloudflare.com") {
        return Some(Brand::Cloudflare);
    }
    if m("ebay.com") {
        return Some(Brand::Ebay);
    }
    if m("shopify.com") || m("myshopify.com") {
        return Some(Brand::Shopify);
    }
    if m("zoom.us") {
        return Some(Brand::Zoom);
    }
    if m("stripe.com") {
        return Some(Brand::Stripe);
    }
    None
}

fn host_is(host: &str, suffix: &str) -> bool {
    let (h, s) = (host.as_bytes(), suffix.as_bytes());
    if h.len() == s.len() {
        return ascii_ci_eq(h, s);
    }
    h.len() > s.len() && h[h.len() - s.len() - 1] == b'.' && ascii_ci_eq(&h[h.len() - s.len()..], s)
}

fn ascii_ci_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.eq_ignore_ascii_case(y))
}

fn contains_ascii_ci(haystack: &[u8], needle: &[u8]) -> bool {
    let Some(&first) = needle.first() else {
        return true;
    };
    if needle.len() > haystack.len() {
        return false;
    }
    let last = haystack.len() - needle.len();
    let mut at = 0;
    while at <= last {
        if haystack[at].eq_ignore_ascii_case(&first)
            && ascii_ci_eq(&haystack[at..at + needle.len()], needle)
        {
            return true;
        }
        at += 1;
    }
    false
}

pub fn brand_of(item: &Login) -> Option<Brand> {
    item.icon
        .as_deref()
        .and_then(Brand::from_slug)
        .or_else(|| brand_for_url(&item.url))
}
