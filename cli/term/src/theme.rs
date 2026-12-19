//! Colour, by job (D-94's design tokens in a terminal). A colour never carries a meaning alone: every one has a
//! symbol and a word beside it, so `none` loses nothing. Figures stay in the default foreground, in bold.

use std::str::FromStr;

/// A job a piece of text does; each theme gives it a colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Text, and figures (bold).
    Ink,
    /// Secondary text: labels, table headers.
    Ink2,
    /// An action or the next step: on the arrow only in the 16 colours.
    Accent,
    /// Good, connected, cost down.
    Good,
    /// Failed.
    Bad,
    /// Caution, waiting: never alone.
    Caution,
    /// Cost up.
    Rise,
    /// Charts.
    Chart,
    Provider(Provider),
}

/// The providers with a colour of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Aws,
    Azure,
    Google,
    Kubernetes,
    Datadog,
    DigitalOcean,
    VSphere,
    Other,
}

impl Provider {
    pub fn from_key(key: &str) -> Self {
        match key.to_ascii_lowercase().as_str() {
            "aws" => Self::Aws,
            "azure" => Self::Azure,
            "google" | "gcp" | "google-cloud" => Self::Google,
            "kubernetes" | "k8s" => Self::Kubernetes,
            "datadog" => Self::Datadog,
            "digitalocean" => Self::DigitalOcean,
            "vsphere" => Self::VSphere,
            _ => Self::Other,
        }
    }

    /// The name people know it by; an unknown key is shown as it came.
    pub fn name(key: &str) -> String {
        match Self::from_key(key) {
            Self::Aws => "AWS".into(),
            Self::Azure => "Azure".into(),
            Self::Google => "Google Cloud".into(),
            Self::Kubernetes => "Kubernetes".into(),
            Self::Datadog => "Datadog".into(),
            Self::DigitalOcean => "DigitalOcean".into(),
            Self::VSphere => "vSphere".into(),
            Self::Other => key.to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub const fn hex(v: u32) -> Self {
        Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }

    /// WCAG relative luminance.
    pub fn luminance(self) -> f64 {
        let ch = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(self.0) + 0.7152 * ch(self.1) + 0.0722 * ch(self.2)
    }

    /// WCAG contrast ratio between two colours.
    pub fn contrast(self, other: Rgb) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        let (hi, lo) = if a > b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }
}

/// A truecolor palette: a colour for each job, and the background it was made for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub name: &'static str,
    pub background: Rgb,
    pub ink: Rgb,
    pub ink2: Rgb,
    pub accent: Rgb,
    pub good: Rgb,
    pub bad: Rgb,
    pub caution: Rgb,
    pub rise: Rgb,
    pub chart: Rgb,
    pub aws: Rgb,
    pub azure: Rgb,
    pub google: Rgb,
    pub kubernetes: Rgb,
    pub datadog: Rgb,
    pub digitalocean: Rgb,
    pub vsphere: Rgb,
    /// Whether the full-screen view paints `background` behind everything, so the palette reads the same in any
    /// terminal theme.
    pub paints_background: bool,
}

impl Palette {
    pub fn colour(&self, role: Role) -> Rgb {
        match role {
            Role::Ink => self.ink,
            Role::Ink2 => self.ink2,
            Role::Accent => self.accent,
            Role::Good => self.good,
            Role::Bad => self.bad,
            Role::Caution => self.caution,
            Role::Rise => self.rise,
            Role::Chart => self.chart,
            Role::Provider(p) => match p {
                Provider::Aws => self.aws,
                Provider::Azure => self.azure,
                Provider::Google => self.google,
                Provider::Kubernetes => self.kubernetes,
                Provider::Datadog => self.datadog,
                Provider::DigitalOcean => self.digitalocean,
                Provider::VSphere | Provider::Other => self.vsphere,
            },
        }
    }
}

/// Nord (nordtheme.com): Polar Night behind, Snow Storm for text, Frost and Aurora for the jobs. Its red (nord11) and
/// purple (nord15) sit under 4.5 to 1 on nord0, as D-94's check found; the symbol and the word carry those meanings.
pub const NORD: Palette = Palette {
    name: "nord",
    background: Rgb::hex(0x2e3440),   // nord0
    ink: Rgb::hex(0xeceff4),          // nord6
    ink2: Rgb::hex(0xd8dee9),         // nord4
    accent: Rgb::hex(0x88c0d0),       // nord8, Nord's own accent
    good: Rgb::hex(0xa3be8c),         // nord14
    bad: Rgb::hex(0xbf616a),          // nord11
    caution: Rgb::hex(0xebcb8b),      // nord13
    rise: Rgb::hex(0xd08770),         // nord12
    chart: Rgb::hex(0x81a1c1),        // nord9
    aws: Rgb::hex(0xd08770),          // nord12
    azure: Rgb::hex(0x81a1c1),        // nord9
    google: Rgb::hex(0xa3be8c),       // nord14
    kubernetes: Rgb::hex(0x88c0d0),   // nord8
    datadog: Rgb::hex(0xb48ead),      // nord15
    digitalocean: Rgb::hex(0x5e81ac), // nord10
    vsphere: Rgb::hex(0xd8dee9),      // nord4
    paints_background: true,
};

/// qloudpulse's light token set.
pub const QLOUDPULSE_LIGHT: Palette = Palette {
    name: "qloudpulse-light",
    background: Rgb::hex(0xffffff),
    ink: Rgb::hex(0x17162b),
    ink2: Rgb::hex(0x56546f),
    accent: Rgb::hex(0xd64029),
    good: Rgb::hex(0x0c5d56),
    bad: Rgb::hex(0x982d1d),
    caution: Rgb::hex(0x805300),
    rise: Rgb::hex(0xb45309),
    chart: Rgb::hex(0x3f3d6b),
    aws: Rgb::hex(0xc45500),
    azure: Rgb::hex(0x0078d4),
    google: Rgb::hex(0x1e8e3e),
    kubernetes: Rgb::hex(0x326ce5),
    datadog: Rgb::hex(0x632ca6),
    digitalocean: Rgb::hex(0x0080ff),
    vsphere: Rgb::hex(0x607078),
    paints_background: false,
};

/// qloudpulse's dark token set.
pub const QLOUDPULSE_DARK: Palette = Palette {
    name: "qloudpulse-dark",
    background: Rgb::hex(0x17162b),
    ink: Rgb::hex(0xeceaf7),
    ink2: Rgb::hex(0xb0aecb),
    accent: Rgb::hex(0xfb5f58),
    good: Rgb::hex(0x4fd1c5),
    bad: Rgb::hex(0xfc9691),
    caution: Rgb::hex(0xf2c55c),
    rise: Rgb::hex(0xf5b14c),
    chart: Rgb::hex(0xa9a8e0),
    aws: Rgb::hex(0xff9900),
    azure: Rgb::hex(0x2892df),
    google: Rgb::hex(0x34a853),
    kubernetes: Rgb::hex(0x5b8cf0),
    datadog: Rgb::hex(0xa57fdc),
    digitalocean: Rgb::hex(0x0080ff),
    vsphere: Rgb::hex(0x8fa0a8),
    paints_background: false,
};

/// The 16 named colours, whose shade the person's theme decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ansi {
    Default,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
}

impl Ansi {
    pub fn for_role(role: Role) -> Self {
        match role {
            Role::Ink | Role::Ink2 => Ansi::Default,
            Role::Accent | Role::Bad => Ansi::Red,
            Role::Good => Ansi::Green,
            Role::Caution | Role::Rise => Ansi::Yellow,
            Role::Chart => Ansi::Blue,
            Role::Provider(p) => match p {
                Provider::Aws => Ansi::Yellow,
                Provider::Azure | Provider::DigitalOcean => Ansi::Blue,
                Provider::Google => Ansi::Green,
                Provider::Kubernetes => Ansi::Cyan,
                Provider::Datadog => Ansi::Magenta,
                Provider::VSphere | Provider::Other => Ansi::Default,
            },
        }
    }

    pub fn code(self) -> Option<u8> {
        match self {
            Ansi::Default => None,
            Ansi::Red => Some(31),
            Ansi::Green => Some(32),
            Ansi::Yellow => Some(33),
            Ansi::Blue => Some(34),
            Ansi::Magenta => Some(35),
            Ansi::Cyan => Some(36),
        }
    }
}

/// How the output is coloured, once decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    /// No escape codes at all: piped output, `--plain`.
    None,
    /// No colour at a terminal (NO_COLOR, `--no-color`, `--theme none`): bold still carries the figure.
    Bold,
    Ansi16,
    Truecolor(Palette),
}

/// What `--theme` asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeChoice {
    /// Nord: the default.
    Nord,
    /// qloudpulse light or dark when the terminal reports its background, the 16 colours when it doesn't.
    Auto,
    QloudpulseLight,
    QloudpulseDark,
    Ansi16,
    None,
}

impl FromStr for ThemeChoice {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s.to_ascii_lowercase().as_str() {
            "nord" => Self::Nord,
            "auto" => Self::Auto,
            "qloudpulse-light" | "light" => Self::QloudpulseLight,
            "qloudpulse-dark" | "dark" => Self::QloudpulseDark,
            "ansi16" | "16" => Self::Ansi16,
            "none" | "no" | "off" => Self::None,
            other => {
                return Err(format!(
                    "no theme {other:?}: use nord, auto, qloudpulse-light, qloudpulse-dark, ansi16 or none"
                ));
            }
        })
    }
}

/// What the environment says about colour.
#[derive(Debug, Clone, Default)]
pub struct Env {
    pub no_color: bool,
    pub is_terminal: bool,
    /// `COLORTERM` says truecolor or 24bit.
    pub truecolor: bool,
    /// From `COLORFGBG`: true for a light background, when it says.
    pub light_background: Option<bool>,
}

impl Env {
    pub fn read(is_terminal: bool) -> Self {
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        Env {
            no_color: var("NO_COLOR").is_some(),
            is_terminal,
            truecolor: var("COLORTERM").is_some_and(|v| v == "truecolor" || v == "24bit"),
            light_background: var("COLORFGBG").and_then(|v| background_from_colorfgbg(&v)),
        }
    }
}

/// `COLORFGBG` is `fg;bg` (sometimes `fg;x;bg`): a background of 7 or 15 is light, 0 to 6 and 8 dark.
pub fn background_from_colorfgbg(value: &str) -> Option<bool> {
    let bg: u8 = value.rsplit(';').next()?.trim().parse().ok()?;
    match bg {
        7 | 15 => Some(true),
        0..=6 | 8 => Some(false),
        _ => None,
    }
}

/// The theme for this run: no colour when `NO_COLOR` is set, with `--no-color`, or when the output is not a
/// terminal. A truecolor palette falls back to the 16 colours where the terminal does not say it has truecolor.
pub fn decide(choice: ThemeChoice, no_color_flag: bool, env: &Env) -> Theme {
    if !env.is_terminal {
        return Theme::None;
    }
    if no_color_flag || env.no_color || choice == ThemeChoice::None {
        return Theme::Bold;
    }
    let palette = match choice {
        ThemeChoice::Nord => NORD,
        ThemeChoice::QloudpulseLight => QLOUDPULSE_LIGHT,
        ThemeChoice::QloudpulseDark => QLOUDPULSE_DARK,
        ThemeChoice::Ansi16 => return Theme::Ansi16,
        ThemeChoice::Auto => match env.light_background {
            Some(true) => QLOUDPULSE_LIGHT,
            Some(false) => QLOUDPULSE_DARK,
            None => return Theme::Ansi16,
        },
        ThemeChoice::None => unreachable!(),
    };
    if env.truecolor {
        Theme::Truecolor(palette)
    } else {
        Theme::Ansi16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROLES: [Role; 8] = [
        Role::Ink,
        Role::Ink2,
        Role::Accent,
        Role::Good,
        Role::Bad,
        Role::Caution,
        Role::Rise,
        Role::Chart,
    ];

    #[test]
    fn qloudpulse_sets_pass_on_their_own_background() {
        // D-94: qloudpulse's own colours pass 4.5 to 1 when the set matches the background.
        for p in [QLOUDPULSE_LIGHT, QLOUDPULSE_DARK] {
            for role in ROLES {
                let c = p.colour(role).contrast(p.background);
                assert!(c >= 4.5, "{} {role:?}: {c:.1}", p.name);
            }
        }
    }

    #[test]
    fn nord_text_passes_and_its_red_is_as_d94_measured() {
        for role in [
            Role::Ink,
            Role::Ink2,
            Role::Accent,
            Role::Good,
            Role::Caution,
            Role::Chart,
        ] {
            let c = NORD.colour(role).contrast(NORD.background);
            assert!(c >= 4.5, "nord {role:?}: {c:.1}");
        }
        let red = NORD.bad.contrast(NORD.background);
        assert!((3.0..3.3).contains(&red), "nord red {red:.2}");
    }

    #[test]
    fn no_color_wins() {
        let env = Env {
            is_terminal: true,
            truecolor: true,
            ..Env::default()
        };
        assert_eq!(decide(ThemeChoice::Nord, false, &env), Theme::Truecolor(NORD));
        assert_eq!(decide(ThemeChoice::Nord, true, &env), Theme::Bold);
        assert_eq!(
            decide(
                ThemeChoice::Nord,
                false,
                &Env {
                    no_color: true,
                    ..env.clone()
                }
            ),
            Theme::Bold
        );
        assert_eq!(
            decide(
                ThemeChoice::Nord,
                false,
                &Env {
                    is_terminal: false,
                    ..env.clone()
                }
            ),
            Theme::None
        );
        assert_eq!(
            decide(
                ThemeChoice::Nord,
                false,
                &Env {
                    truecolor: false,
                    ..env
                }
            ),
            Theme::Ansi16
        );
    }

    #[test]
    fn auto_follows_the_background() {
        let env = Env {
            is_terminal: true,
            truecolor: true,
            light_background: Some(true),
            ..Env::default()
        };
        assert_eq!(
            decide(ThemeChoice::Auto, false, &env),
            Theme::Truecolor(QLOUDPULSE_LIGHT)
        );
        let env = Env {
            light_background: None,
            ..env
        };
        assert_eq!(decide(ThemeChoice::Auto, false, &env), Theme::Ansi16);
        assert_eq!(background_from_colorfgbg("15;0"), Some(false));
        assert_eq!(background_from_colorfgbg("0;default;15"), Some(true));
        assert_eq!(background_from_colorfgbg("bogus"), None);
    }
}
