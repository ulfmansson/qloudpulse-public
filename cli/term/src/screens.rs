//! The four screens as lines. Each leads with the figure, the table follows, and the sentence for people comes last.
//! With `plain` (piped, `--plain`, or for a screen reader) there are no box or block characters, and every chart's
//! sentence takes the chart's place.

use crate::format::{self, Clock, Money, pct};
use crate::model::*;
use crate::text::{Line, pad, right};
use crate::theme::{Provider, Role};

/// How the screens are written.
#[derive(Debug, Clone)]
pub struct Opts {
    /// This client's name, for the commands a screen suggests.
    pub bin: String,
    pub plain: bool,
    /// 120 columns rather than 80.
    pub wide: bool,
    pub clock: Clock,
}

impl Default for Opts {
    fn default() -> Self {
        Opts {
            bin: "qloudpulse-term".into(),
            plain: false,
            wide: false,
            clock: Clock::default(),
        }
    }
}

impl Opts {
    pub fn width(&self) -> usize {
        if self.wide { 120 } else { 80 }
    }

    fn cmd(&self, c: &str) -> String {
        c.replace("{bin}", &self.bin)
    }

    /// A provider's swatch and name, as a row's key: `■ AWS`, or `AWS` with no block characters.
    fn provider(&self, line: Line, key: &str, width: usize) -> Line {
        let role = Role::Provider(Provider::from_key(key));
        let name = Provider::name(key);
        if self.plain {
            line.key(&name, width + 2, Role::Ink)
        } else {
            line.role(role, "■ ").key(&name, width, Role::Ink)
        }
    }
}

fn title(name: &str, rest: &[String]) -> Line {
    let mut l = Line::new().bold(name);
    for r in rest {
        l = l.ink2(format!(" · {r}"));
    }
    l
}

/// A figure, bold at the start of its line, its label after it in secondary text.
fn figure(value: String, label: Line) -> Line {
    let mut l = Line::new().bold(pad(&value, 13));
    l.spans.extend(label.spans);
    l
}

fn change_role(change: f64) -> Role {
    if change > 0.0 { Role::Rise } else { Role::Good }
}

/// Cost now: is this a real spike?
pub fn cost(c: &CostNow, o: &Opts) -> Vec<Line> {
    let m = Money(&c.currency);
    let tz = o.clock.zone_name();
    let mut out = vec![
        title(
            "Cost",
            &[
                c.company.clone(),
                format!("{}, {tz}", format::period(c.from, c.to, true)),
                format!("updated {}", o.clock.time(c.updated_at)),
            ],
        ),
        Line::blank(),
        figure(m.amount(c.month_to_date), Line::new().ink2("this month so far")),
        figure(
            m.whole(c.forecast),
            Line::new().ink2(format!("forecast for {}", format::month_long(c.to))),
        ),
    ];
    let mut today = Line::new().ink2("today so far");
    if let Some(ch) = c.today.change_pct {
        today = today
            .ink2(", ")
            .role(change_role(ch), pct(ch))
            .ink2(format!(" on {}", c.today.compared_with));
    }
    out.push(figure(m.amount(c.today.amount), today));

    if let (Some(first), Some(last)) = (c.per_day.first(), c.per_day.last()) {
        let low = c.per_day.iter().min_by(|a, b| a.amount.total_cmp(&b.amount)).unwrap();
        let high = c.per_day.iter().max_by(|a, b| a.amount.total_cmp(&b.amount)).unwrap();
        let sentence = format!(
            "low {} on {} · high {} on {}",
            m.whole(low.amount),
            format::day(low.date),
            m.whole(high.amount),
            format::day(high.date)
        );
        out.push(Line::blank());
        let label = format!(", {}", format::period(first.date, last.date, false));
        if o.plain {
            out.push(Line::new().bold("Cost per day").ink(format!("{label}: {sentence}")));
        } else {
            out.push(Line::new().bold("Cost per day").ink(label));
            let values: Vec<f64> = c.per_day.iter().map(|d| d.amount).collect();
            out.push(
                Line::new()
                    .ink2(format!("{} ", format::day(first.date)))
                    .role(Role::Chart, format::sparkline(&values))
                    .ink2(format!(" {}", format::day(last.date))),
            );
            out.push(Line::new().ink2(sentence));
        }
    }

    if !c.providers.is_empty() {
        let bar_width = if o.wide { 40 } else { 14 };
        let prev = c
            .from
            .first_of_month()
            .yesterday()
            .map(format::month)
            .unwrap_or("last month");
        out.push(Line::blank());
        let mut header = Line::new()
            .ink2(pad("Provider", 16))
            .ink2(right("This month", 12))
            .ink2("   ");
        header = header.ink2(pad(&format!("vs {prev}"), 10));
        header = header.ink2("Share");
        out.push(header);
        for (i, p) in c.providers.iter().enumerate() {
            let mut l = o
                .provider(Line::new(), &p.provider, 14)
                .ink(right(&m.amount(p.this_month), 12))
                .ink("   ");
            l = match p.vs_last_month_pct {
                Some(ch) => l.role(change_role(ch), pad(&pct(ch), 10)),
                None => l.ink2(pad("new", 10)),
            };
            if o.plain {
                l = l.ink(right(&format!("{:.0}%", p.share_pct), 4));
            } else {
                l = l.role(Role::Chart, pad(&format::bar(p.share_pct, bar_width), bar_width + 1));
                l = l.ink(right(&format!("{:.0}%", p.share_pct), 4));
            }
            out.push(l.head(i));
            if let Some(problem) = &p.problem {
                let what = match problem.status {
                    Status::Failing => format!("connection failed: {} connections", o.bin),
                    Status::Waiting => "Waiting for first data".to_string(),
                    Status::Receiving | Status::Checked | Status::Unknown => "late".to_string(),
                };
                out.push(
                    Line::new()
                        .ink("  ")
                        .role(Role::Caution, "! ")
                        .ink2(format!("Last read {}, {what}", o.clock.time(problem.last_read)))
                        .detail(i),
                );
            }
        }
    }

    if !c.top_services.is_empty() {
        let name_width = if o.wide { 80 } else { 44 };
        out.push(Line::blank());
        out.push(Line::new().bold("Top services").ink(", this month"));
        for s in &c.top_services {
            let name = match &s.region {
                Some(r) => format!("{}, {r}", s.service),
                None => s.service.clone(),
            };
            out.push(
                Line::new()
                    .ink(pad(&name, name_width))
                    .ink(right(&m.amount(s.amount), 12)),
            );
        }
    }

    out.push(Line::blank());
    if let Some(w) = &c.week {
        let dir = if w.change_pct >= 0.0 { "up" } else { "down" };
        let from = match &w.region {
            Some(r) => format!("{} in {r}", w.service),
            None => w.service.clone(),
        };
        out.push(Line::text(format!(
            "Cost is {dir} {:.0}% on last week, mostly from {from}.",
            w.change_pct.abs()
        )));
    }
    if let Some(failed) = c
        .providers
        .iter()
        .find(|p| p.problem.as_ref().is_some_and(|x| x.status == Status::Failing))
    {
        let last = failed.problem.as_ref().unwrap().last_read;
        out.push(Line::text(format!(
            "{}'s figure stops at {}, the last read that worked.",
            Provider::name(&failed.provider),
            o.clock.time(last)
        )));
    }
    out.push(Line::new().ink2("See why: ").ink(format!("{} why", o.bin)));
    out
}

/// What changed and why: causes ranked, three unless `all`.
pub fn changes(c: &Changes, o: &Opts, all: bool) -> Vec<Line> {
    let m = Money(&c.currency);
    let tz = o.clock.zone_name();
    let total = c.after - c.before;
    let days = (c.to - c.from).get_days() + 1;
    let per = if days == 7 {
        "a week".to_string()
    } else {
        format!("in {days} days")
    };
    let mut out = vec![
        title(
            "What changed",
            &[format!(
                "{} against {}, {tz}",
                format::period(c.from, c.to, false),
                format::period(c.baseline_from, c.baseline_to, true)
            )],
        ),
        Line::blank(),
    ];
    let change_pct = if c.before > 0.0 { total / c.before * 100.0 } else { 0.0 };
    out.push(
        Line::new()
            .bold(m.signed(total))
            .ink2(format!(" {per}, "))
            .role(change_role(total), pct(change_pct))
            .ink(format!("   {} → {}", m.amount(c.before), m.amount(c.after))),
    );

    let shown = if all { c.causes.len() } else { c.causes.len().min(3) };
    for (i, cause) in c.causes.iter().take(shown).enumerate() {
        out.push(Line::blank());
        out.push(
            Line::new()
                .key(&(i + 1).to_string(), 4, Role::Ink)
                .bold(right(&m.signed(cause.amount), 10))
                .ink(format!("   {}", cause.what))
                .head(i),
        );
        let mut since = vec![match cause.trend {
            Trend::Step => format!("Since {}", o.clock.started(&cause.started)),
            Trend::Rising => format!("Rising since {}", o.clock.started(&cause.started)),
            Trend::Steady => format!("Steady rise since {}", o.clock.started(&cause.started)),
        }];
        since.extend(cause.event.iter().cloned());
        since.extend(cause.owner.iter().cloned());
        out.push(Line::new().ink(" ".repeat(17)).ink2(since.join(" · ")).detail(i));
        if let Some(a) = &cause.action {
            let mut l = Line::new().ink(" ".repeat(17)).role(Role::Accent, "→ ").ink(&a.text);
            if let Some(s) = a.saves_per_month {
                l = l.ink(": ").bold(format!("saves {} a month", m.whole(s)));
            }
            out.push(l.detail(i));
        }
    }
    let rest = &c.causes[shown..];
    if !rest.is_empty() {
        let sum: f64 = rest.iter().map(|x| x.amount).sum();
        out.push(Line::blank());
        out.push(
            Line::new()
                .ink(" ".repeat(4))
                .bold(right(&m.signed(sum), 10))
                .ink(format!("   {} smaller changes: ", rest.len()))
                .ink(format!("{} why --all", o.bin)),
        );
    }

    out.push(Line::blank());
    let period = if days == 7 {
        "this week".to_string()
    } else {
        format!("in these {days} days")
    };
    let mut sentence = if total >= 0.0 {
        format!("Cost rose {} {period}.", m.amount(total))
    } else {
        format!("Cost fell {} {period}.", m.amount(-total))
    };
    if total > 0.0
        && let Some(top) = c.causes.first()
    {
        let what = top.short.as_deref().unwrap_or(&top.what);
        sentence.push_str(&format!(
            " {} of it is {what}",
            format::fraction_words(top.amount, total)
        ));
        match (top.started.parse::<jiff::Timestamp>(), &top.event) {
            (Ok(ts), Some(ev)) => {
                let z = ts.to_zoned_datetime(o.clock.tz.clone());
                sentence.push_str(&format!(
                    ", added at {} on {} by the {ev}.",
                    o.clock.time(ts),
                    format::day(z.date())
                ));
            }
            _ => sentence.push_str(&format!(", since {}.", o.clock.started(&top.started))),
        }
    }
    out.push(Line::text(sentence));
    out
}

fn status_word(s: Status) -> (&'static str, &'static str, Role) {
    match s {
        Status::Receiving | Status::Checked => ("✓", "Connected", Role::Good),
        Status::Failing => ("✗", "Failed", Role::Bad),
        Status::Waiting => ("…", "Waiting for first data", Role::Caution),
        Status::Unknown => ("?", "Not checked yet", Role::Ink2),
    }
}

fn names(list: &[String]) -> String {
    match list {
        [] => String::new(),
        [a] => a.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// Every connection's health, the failed ones first with their fix.
pub fn connections(c: &Connections, o: &Opts) -> Vec<Line> {
    let count = |f: fn(Status) -> bool| c.connections.iter().filter(|x| f(x.status)).count();
    let mut out = vec![
        title(
            "Connections",
            &[c.company.clone(), format!("checked {}", o.clock.time(c.checked_at))],
        ),
        Line::blank(),
    ];
    let mut counts = Line::new();
    for (i, (n, word)) in [
        (count(Status::is_connected), "connected"),
        (count(|s| s == Status::Failing), "failed"),
        (count(|s| s == Status::Waiting), "waiting for first data"),
        (count(|s| s == Status::Unknown), "not checked yet"),
    ]
    .into_iter()
    .filter(|(n, _)| *n > 0)
    .enumerate()
    {
        if i > 0 {
            counts = counts.ink2(" · ");
        }
        counts = counts.bold(n.to_string()).ink(format!(" {word}"));
    }
    out.push(counts);

    let mut sorted: Vec<&Connection> = c.connections.iter().collect();
    sorted.sort_by_key(|x| match x.status {
        Status::Failing => 0,
        Status::Receiving | Status::Checked => 1,
        Status::Waiting => 2,
        Status::Unknown => 3,
    });
    let status_col = if o.wide { 52 } else { 40 };
    for (i, conn) in sorted.iter().enumerate() {
        let (sym, word, role) = status_word(conn.status);
        out.push(Line::blank());
        let l = Line::new().role(role, format!("{sym} "));
        let l = o.provider(l, &conn.provider, 12);
        let used = 2 + 14;
        out.push(l.ink(pad(&conn.scope, status_col - used)).role(role, word).head(i));
        let when = match conn.status {
            Status::Failing => conn.since.map(|t| format!("since {}", o.clock.time(t))),
            Status::Receiving | Status::Checked => conn.last_read.map(|t| format!("last read {}", o.clock.time(t))),
            Status::Waiting => conn.due.map(|t| format!("due about {}", o.clock.time(t))),
            Status::Unknown => None,
        };
        if let Some(w) = when {
            out.push(Line::new().ink(" ".repeat(status_col)).ink2(w).detail(i));
        }
        for d in &conn.details {
            out.push(Line::new().ink(format!("    {}", o.cmd(d))).detail(i));
        }
        if let Some(fix) = &conn.fix {
            match &fix.command {
                Some(cmd) => {
                    out.push(
                        Line::new()
                            .ink("    ")
                            .role(Role::Accent, "Fix: ")
                            .ink(format!("{}, then run", fix.text))
                            .detail(i),
                    );
                    out.push(Line::new().ink(format!("      {}", o.cmd(cmd))).detail(i));
                }
                None => out.push(
                    Line::new()
                        .ink("    ")
                        .role(Role::Accent, "Fix: ")
                        .ink(&fix.text)
                        .detail(i),
                ),
            }
        }
        if conn.status == Status::Failing
            && let Some(last) = conn.last_read
        {
            out.push(
                Line::new()
                    .ink(format!(
                        "    {}'s cost stops at {}, the last read that worked.",
                        Provider::name(&conn.provider),
                        o.clock.time(last)
                    ))
                    .detail(i),
            );
        }
    }

    out.push(Line::blank());
    let of = |f: fn(Status) -> bool| -> Vec<String> {
        sorted
            .iter()
            .filter(|x| f(x.status))
            .map(|x| Provider::name(&x.provider))
            .collect()
    };
    for conn in sorted.iter().filter(|x| x.status == Status::Failing) {
        let since = conn
            .since
            .map(|t| format!(" since {}", o.clock.time(t)))
            .unwrap_or_default();
        out.push(Line::text(format!(
            "{} has failed{since}, so its cost stops at the last read.",
            Provider::name(&conn.provider)
        )));
    }
    let mut tail = Vec::new();
    let ok = of(Status::is_connected);
    if !ok.is_empty() {
        tail.push(format!(
            "{} {} connected.",
            names(&ok),
            if ok.len() == 1 { "is" } else { "are" }
        ));
    }
    let waiting = of(|s| s == Status::Waiting);
    if !waiting.is_empty() {
        tail.push(format!(
            "{} {} for {} first data.",
            names(&waiting),
            if waiting.len() == 1 { "waits" } else { "wait" },
            if waiting.len() == 1 { "its" } else { "their" }
        ));
    }
    if !tail.is_empty() {
        out.push(Line::text(tail.join(" ")));
    }
    if c.connections.is_empty() {
        out.push(Line::text(format!(
            "Nothing is connected yet. Connect a provider in qloudpulse, then run {} connections.",
            o.bin
        )));
    }
    out
}

/// The line a watch starts with.
pub fn watch_header(w: &Watch, interactive: bool) -> Vec<Line> {
    let stop = if interactive {
        "q stops watching, not the connection"
    } else {
        "Ctrl-C stops watching, not the connection"
    };
    vec![
        Line::new()
            .bold(format!(
                "Watching {} account {}",
                Provider::name(&w.provider),
                w.account
            ))
            .ink2(format!(" · {stop}")),
        Line::blank(),
    ]
}

/// One step of a watch, and the lines under it.
pub fn watch_step(s: &WatchStep, o: &Opts) -> Vec<Line> {
    let (sym, role) = match s.state {
        StepState::Done => ("✓", Role::Good),
        StepState::Warning => ("!", Role::Caution),
        StepState::Working => ("…", Role::Caution),
    };
    let mut out = vec![
        Line::new()
            .role(role, format!("{sym} "))
            .ink2(format!("{}  ", o.clock.seconds(s.at)))
            .ink(&s.text),
    ];
    for m in &s.more {
        out.push(Line::new().ink(format!("{}{}", " ".repeat(12), o.cmd(m))));
    }
    out
}

/// The end of a watch: the first figure.
pub fn watch_end(w: &Watch, f: &FirstFigure, o: &Opts) -> Vec<Line> {
    let m = Money(&w.currency);
    vec![
        Line::new()
            .role(Role::Good, "✓ ")
            .ink2(format!("{}  ", o.clock.seconds(f.at)))
            .ink("First figure: ")
            .bold(format!("{} an hour", m.amount(f.per_hour)))
            .ink(if f.basis.is_empty() {
                String::new()
            } else {
                format!(", {}", f.basis)
            }),
        Line::blank(),
        Line::text(format!(
            "{}{} account {} is connected. Its cost is on the Overview.",
            " ".repeat(12),
            Provider::name(&w.provider),
            w.account
        )),
    ]
}

fn diff_symbol(a: DiffAction) -> (&'static str, Role) {
    match a {
        DiffAction::Add => ("+", Role::Rise),
        DiffAction::Change => ("~", Role::Caution),
        DiffAction::Remove => ("-", Role::Good),
        DiffAction::NotCounted => ("?", Role::Ink2),
    }
}

fn diff_sentence(d: &Diff) -> String {
    let m = Money(&d.currency);
    let total = d.after - d.before;
    let verb = if total >= 0.0 { "adds" } else { "saves" };
    let mut s = format!("This change {verb} about {} a month", m.whole(total.abs()));
    if let Some(driver) = &d.driver {
        s.push_str(&format!(", mostly from {driver}"));
    }
    s.push('.');
    s
}

/// A change's cost diff: what a plan adds to the monthly cost.
pub fn diff(d: &Diff, o: &Opts) -> Vec<Line> {
    let m = Money(&d.currency);
    let total = d.after - d.before;
    let change_pct = if d.before > 0.0 { total / d.before * 100.0 } else { 0.0 };
    let basis = if d.basis.is_empty() {
        format!("{} a month", m.code())
    } else {
        format!("{}, {} a month", d.basis, m.code())
    };
    let mut out = vec![
        title("Cost of this change", &[d.file.clone(), basis]),
        Line::blank(),
        Line::new()
            .bold(format!("{} a month", m.signed(total)))
            .ink(", ")
            .role(change_role(total), pct(change_pct))
            .ink(format!(
                "   {} → {} for what it touches",
                m.amount(d.before),
                m.amount(d.after)
            )),
        Line::blank(),
    ];
    let addr = if o.wide { 60 } else { 32 };
    for (i, item) in d.items.iter().enumerate() {
        let (sym, role) = diff_symbol(item.action);
        let amount = match item.monthly {
            Some(v) => Line::new().role(change_role(v), right(&m.signed(v), 12)),
            None => Line::new().ink2(right("not counted", 12)),
        };
        let mut l = Line::new()
            .role(role, format!("{sym} "))
            .key(&item.address, addr, Role::Ink);
        l.spans.extend(amount.spans);
        out.push(l.head(i));
        out.push(Line::new().ink2(format!("  {}", item.what)).detail(i));
    }
    out.push(Line::blank());
    out.push(Line::text(diff_sentence(d)));
    out
}

/// The diff as Markdown, for a pull request comment: no colour.
pub fn diff_markdown(d: &Diff) -> String {
    let m = Money(&d.currency);
    let total = d.after - d.before;
    let change_pct = if d.before > 0.0 { total / d.before * 100.0 } else { 0.0 };
    let mut s = format!(
        "**Cost of this change: {} a month ({})**",
        m.signed(total),
        format::pct_words(change_pct)
    );
    if !d.basis.is_empty() {
        s.push_str(&format!(", {}", d.basis));
    }
    s.push_str(".\n\n| Change | Resource | What | A month |\n|---|---|---|---:|\n");
    for item in &d.items {
        let word = match item.action {
            DiffAction::Add => "Add",
            DiffAction::Change => "Change",
            DiffAction::Remove => "Remove",
            DiffAction::NotCounted => "Not counted",
        };
        let what = item.what.replace(" → ", " to ").replace('|', "\\|");
        let amount = item.monthly.map(|v| m.signed(v)).unwrap_or_default();
        let what = if item.action == DiffAction::NotCounted {
            what
        } else {
            what.replace("removed, ", "")
        };
        s.push_str(&format!(
            "| {word} | {} | {what} | {amount} |\n",
            item.address.replace('|', "\\|")
        ));
    }
    s.push('\n');
    s.push_str(&diff_sentence(d));
    s.push('\n');
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    fn text(lines: &[Line]) -> String {
        lines.iter().map(|l| l.plain() + "\n").collect()
    }

    #[test]
    fn cost_leads_with_the_figure() {
        let t = text(&cost(&demo::cost(), &Opts::default()));
        assert!(
            t.starts_with(
                "Cost · Fjord Freight · 1-19 Dec 2026, UTC · updated 14:00 UTC\n\n$22,419.70   this month so far\n"
            ),
            "{t}"
        );
        assert!(t.contains("$42,400      forecast for December"));
        assert!(t.contains("$931.90      today so far, ▲ 40% on the same hours last Saturday"));
        assert!(t.contains("low $1,102 on 5 Dec · high $1,612 on 18 Dec"));
        assert!(t.contains("vs Nov"));
        assert!(t.contains("■ AWS"));
        assert!(t.contains("! Last read 11:00 UTC, connection failed: qloudpulse-term connections"));
        assert!(t.contains("Cost is up 18% on last week, mostly from Amazon EC2 in eu-north-1."));
        assert!(t.trim_end().ends_with("See why: qloudpulse-term why"));
        for l in t.lines() {
            assert!(l.chars().count() <= 80, "over 80 columns: {l}");
        }
    }

    #[test]
    fn plain_has_no_block_characters_and_the_chart_is_a_sentence() {
        let o = Opts {
            plain: true,
            ..Opts::default()
        };
        let t = text(&cost(&demo::cost(), &o))
            + &text(&connections(&demo::connections(), &o))
            + &text(&diff(&demo::diff("plan.json"), &o));
        for c in ['■', '█', '▁', '▇', '─'] {
            assert!(!t.contains(c), "{c} in plain output");
        }
        assert!(t.contains("Cost per day, 5-18 Dec: low $1,102 on 5 Dec · high $1,612 on 18 Dec"));
    }

    #[test]
    fn changes_ranks_three_and_sums_the_rest() {
        let t = text(&changes(&demo::changes(), &Opts::default(), false));
        assert!(t.starts_with("What changed · 12-18 Dec against 5-11 Dec 2026, UTC\n\n+$1,412.80 a week, ▲ 18%   $7,850.20 → $9,263.00\n"), "{t}");
        assert!(t.contains("1     +$968.40   Amazon EC2, eu-north-1: 6 more c7g.2xlarge nodes"));
        assert!(t.contains("Since 16 Dec 09:12 UTC · deploy of api v4.12 · team-checkout"));
        assert!(t.contains("→ Scale api nodes back to 4: saves $4,150 a month"));
        assert!(t.contains("Rising since 14 Dec · team-data"));
        assert!(t.contains("+$45.10   6 smaller changes: qloudpulse-term why --all"));
        assert!(t.contains("Cost rose $1,412.80 this week. Two thirds of it is 6 more EC2 nodes, added at 09:12 UTC on 16 Dec by the deploy of api v4.12."));
        let all = text(&changes(&demo::changes(), &Opts::default(), true));
        assert!(all.contains("9       +$3.10"));
        assert!(!all.contains("smaller changes"));
    }

    #[test]
    fn connections_put_the_failed_first() {
        let c = demo::connections();
        assert!(c.has_failed());
        let t = text(&connections(&c, &Opts::default()));
        assert!(t.contains("2 connected · 1 failed · 1 waiting for first data"));
        let failed = t.find("✗ ■ Datadog     datadoghq.eu            Failed").expect(&t);
        assert!(failed < t.find("✓ ■ AWS").unwrap());
        assert!(t.contains("      qloudpulse-term connections check datadog"));
        assert!(t.contains("Datadog's cost stops at 11:00 UTC, the last read that worked."));
        assert!(t.contains("Datadog has failed since 11:40 UTC, so its cost stops at the last read.\nAWS and Azure are connected. Kubernetes waits for its first data."));
    }

    #[test]
    fn the_backends_five_words_read_as_the_glossarys() {
        let mut c = demo::connections();
        c.connections[3].status = Status::Unknown;
        let t = text(&connections(&c, &Opts::default()));
        assert!(t.contains("2 connected · 1 failed · 1 not checked yet"), "{t}");
        assert!(t.contains("? ■ Kubernetes"));
        assert!(
            t.lines()
                .any(|l| l.starts_with("✓ ■ Azure") && l.trim_end().ends_with("Connected")),
            "checked is connected"
        );
        let raw = serde_json::to_string(&demo::connections()).unwrap();
        assert!(raw.contains("\"status\":\"failing\"") && raw.contains("\"status\":\"checked\""));
    }

    #[test]
    fn diff_text_and_markdown() {
        let d = demo::diff("plan.json");
        let t = text(&diff(&d, &Opts::default()));
        assert!(t.starts_with("Cost of this change · plan.json · estimated from list prices, USD a month\n\n+$1,086.20 a month, ▲ 7.6%   $14,292.00 → $15,378.20 for what it touches"), "{t}");
        assert!(t.contains("? aws_lambda_function.resize       not counted"));
        assert!(t.contains("This change adds about $1,086 a month, mostly from 3 more worker nodes."));
        let md = diff_markdown(&d);
        assert!(
            md.starts_with("**Cost of this change: +$1,086.20 a month (up 7.6%)**, estimated from list prices."),
            "{md}"
        );
        assert!(
            md.contains("| Change | aws_db_instance.orders | db.r6g.large to db.r6g.xlarge, us-west-2 | +$420.40 |")
        );
        assert!(md.contains("| Remove | aws_nat_gateway.legacy | us-east-1 | -$47.00 |"));
        assert!(md.contains("| Not counted | aws_lambda_function.resize | depends on use |  |"));
        assert!(!md.contains('\x1b'));
    }

    #[test]
    fn watch_ends_at_the_first_figure() {
        let w = demo::watch("111122223333", 99);
        let o = Opts::default();
        let mut lines = watch_header(&w, true);
        for s in &w.steps {
            lines.extend(watch_step(s, &o));
        }
        lines.extend(watch_end(&w, w.first_figure.as_ref().unwrap(), &o));
        let t = text(&lines);
        assert!(t.starts_with("Watching AWS account 111122223333 · q stops watching, not the connection"));
        assert!(t.contains("✓ 14:05:02  Role qloudpulse-read found and can be assumed"));
        assert!(t.contains("            Set it up: qloudpulse-term connect aws --bill-export"));
        assert!(t.contains("✓ 14:48:40  First figure: $41.20 an hour, estimated from list prices"));
    }

    #[test]
    fn rows_are_marked_for_the_full_screen_view() {
        use crate::text::RowPart;
        let lines = connections(&demo::connections(), &Opts::default());
        let heads = lines.iter().filter(|l| matches!(l.row, Some(RowPart::Head(_)))).count();
        assert_eq!(heads, 4);
    }
}
