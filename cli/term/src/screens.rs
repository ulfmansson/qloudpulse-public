//! The screens as lines. Each leads with the figure, the table follows, and the sentence for people comes last.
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
    let mut head: Vec<String> = c.company.iter().cloned().collect();
    head.push(format!("{}, {tz}", format::period(c.from, c.to, true)));
    if let Some(t) = c.updated_at {
        head.push(format!("updated {}", o.clock.time(t)));
    } else if let Some(d) = c.through {
        head.push(format!("bill in to {}", format::day(d)));
    }
    let mut out = vec![
        title("Cost", &head),
        Line::blank(),
        figure(m.amount(c.month_to_date), Line::new().ink2("this month so far")),
    ];
    if let Some(f) = c.forecast {
        out.push(figure(
            m.whole(f),
            Line::new().ink2(format!("forecast for {}", format::month_long(c.to))),
        ));
    }
    if let Some(t) = &c.today {
        let mut today = Line::new().ink2(&t.label);
        if let Some(ch) = t.change_pct {
            today = today
                .ink2(", ")
                .role(change_role(ch), pct(ch))
                .ink2(format!(" on {}", t.compared_with));
        }
        out.push(figure(m.amount(t.amount), today));
    }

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
                let text = match problem.last_read {
                    Some(t) => format!("Last read {}, {what}", o.clock.time(t)),
                    None => what[..1].to_uppercase() + &what[1..],
                };
                out.push(Line::new().ink("  ").role(Role::Caution, "! ").ink2(text).detail(i));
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
        out.push(Line::text(match failed.problem.as_ref().unwrap().last_read {
            Some(last) => format!(
                "{}'s figure stops at {}, the last read that worked.",
                Provider::name(&failed.provider),
                o.clock.time(last)
            ),
            None => format!(
                "{}'s connection has failed, so its figure stops at its last read.",
                Provider::name(&failed.provider)
            ),
        }));
    }
    if !c.other_currencies.is_empty() {
        out.push(Line::text(format!(
            "The bill also has amounts in {}, left out here: qloudpulse never converts currencies.",
            names(&c.other_currencies)
        )));
    }
    if c.forecast.is_none() {
        out.push(Line::text(format!(
            "qloudpulse's API has no forecast yet: {} --demo shows one.",
            o.bin
        )));
        out.push(Line::new().ink2("See what changed: ").ink(format!("{} why", o.bin)));
    } else {
        out.push(Line::new().ink2("See why: ").ink(format!("{} why", o.bin)));
    }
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
        format!("in {days} day{}", if days == 1 { "" } else { "s" })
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
        let mut since: Vec<String> = cause.provider.iter().map(|p| Provider::name(p)).collect();
        if let (Some(b), Some(a)) = (cause.before, cause.after) {
            since.push(format!("{} → {}", m.amount(b), m.amount(a)));
        }
        if let Some(started) = &cause.started {
            let word = match cause.trend {
                Some(Trend::Rising) => "Rising since",
                Some(Trend::Steady) => "Steady rise since",
                Some(Trend::Step) | None => "Since",
            };
            since.push(format!("{word} {}", o.clock.started(started)));
        }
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
                .ink(format!(
                    "   {} smaller change{}: ",
                    rest.len(),
                    if rest.len() == 1 { "" } else { "s" }
                ))
                .ink(format!("{} why --all", o.bin)),
        );
    }

    out.push(Line::blank());
    let period = if days == 7 {
        "this week".to_string()
    } else {
        format!("in {days} day{}", if days == 1 { "" } else { "s" })
    };
    let mut sentence = if c.before == 0.0 && c.after == 0.0 && c.causes.is_empty() {
        "The bill has no cost in either period.".to_string()
    } else if total.abs() < 0.005 {
        format!("Cost did not change {period}.")
    } else if total > 0.0 {
        format!("Cost rose {} {period}.", m.amount(total))
    } else {
        format!("Cost fell {} {period}.", m.amount(-total))
    };
    // Only the bill is known: name what moved furthest the way the total did, and say what is missing.
    let bill_only = c.causes.iter().all(|x| x.started.is_none());
    if bill_only {
        if total.abs() >= 0.005
            && let Some(top) = c.causes.iter().find(|x| x.amount * total > 0.0)
        {
            let word = if total > 0.0 { "rise" } else { "fall" };
            sentence.push_str(&format!(" The largest {word} is {}.", top.what));
        }
    } else if total > 0.0
        && let Some(top) = c.causes.first()
        && let Some(started) = &top.started
    {
        let what = top.short.as_deref().unwrap_or(&top.what);
        sentence.push_str(&format!(
            " {} of it is {what}",
            format::fraction_words(top.amount, total)
        ));
        match (started.parse::<jiff::Timestamp>(), &top.event) {
            (Ok(ts), Some(ev)) => {
                let z = ts.to_zoned_datetime(o.clock.tz.clone());
                sentence.push_str(&format!(
                    ", added at {} on {} by the {ev}.",
                    o.clock.time(ts),
                    format::day(z.date())
                ));
            }
            _ => sentence.push_str(&format!(", since {}.", o.clock.started(started))),
        }
    }
    out.push(Line::text(sentence));
    if !c.other_currencies.is_empty() {
        out.push(Line::text(format!(
            "The bill also has amounts in {}, left out here: qloudpulse never converts currencies.",
            names(&c.other_currencies)
        )));
    }
    if bill_only {
        out.push(Line::text(
            "This is from the bill, which says what moved, not why: qloudpulse's API",
        ));
        out.push(Line::text(format!(
            "has no causes, owners or savings yet. {} --demo shows them.",
            o.bin
        )));
    }
    out
}

/// How many lines Savings and Waste list unless `--all`.
const TOP: usize = 5;

/// `s` cut to `width` characters with `…`: a resource's name can be longer than the screen. Piped text stays whole.
fn clip(s: &str, width: usize, o: &Opts) -> String {
    if o.plain || s.chars().count() <= width {
        s.to_string()
    } else {
        s.chars().take(width.saturating_sub(1)).collect::<String>() + "…"
    }
}

/// A numbered line with an amount and what it is, and its details under it.
fn item(out: &mut Vec<Line>, i: usize, amount: String, what: &str, details: Vec<String>, o: &Opts) {
    let room = o.width() - 17;
    out.push(
        Line::new()
            .key(&(i + 1).to_string(), 4, Role::Ink)
            .bold(right(&amount, 10))
            .ink(format!("   {}", clip(what, room, o)))
            .head(i),
    );
    if !details.is_empty() {
        let text = clip(&details.join(" · "), room, o);
        out.push(Line::new().ink(" ".repeat(17)).ink2(text).detail(i));
    }
}

fn of(kind: Option<&str>, resource: Option<&str>) -> String {
    match (kind, resource) {
        (Some(k), Some(r)) => format!("{k}: {r}"),
        (Some(x), None) | (None, Some(x)) => x.to_string(),
        (None, None) => "Not named".to_string(),
    }
}

/// A report's day is a day in UTC, whatever `--tz` says.
fn report_title(name: &str, day: Option<jiff::civil::Date>) -> Line {
    match day {
        Some(d) => title(name, &[format!("worked out {}, UTC", format::period(d, d, true))]),
        None => title(name, &[]),
    }
}

/// Savings: what to change first to spend less.
pub fn savings(s: &Savings, o: &Opts, all: bool) -> Vec<Line> {
    let m = Money(&s.currency);
    let mut out = vec![report_title("Savings", s.day), Line::blank()];
    if s.day.is_none() {
        out.push(Line::text("qloudpulse has worked out no savings in the last weeks."));
        return out;
    }
    let plural = |n: u64| if n == 1 { "change" } else { "changes" };
    out.push(figure(
        m.amount(s.saving_per_month),
        Line::new().ink2(format!("a month could be saved, by {} {}", s.count, plural(s.count))),
    ));
    if let (Some(saved), Some(done)) = (s.saved_per_month, s.done)
        && done > 0
    {
        out.push(figure(
            m.amount(saved),
            Line::new().ink2(format!("a month is saved by {done} {} already made", plural(done))),
        ));
    }
    out.push(Line::blank());
    let shown = if all { s.changes.len() } else { s.changes.len().min(TOP) };
    for (i, c) in s.changes[..shown].iter().enumerate() {
        // At 80 columns the account stands for its provider, so the risk at the end is not cut.
        let provider = c.provider.as_ref().filter(|_| o.wide || o.plain || c.account.is_none());
        let mut details: Vec<String> = provider.into_iter().chain(&c.account).cloned().collect();
        if c.count > 1 {
            details.push(format!("{} changes", c.count));
        }
        details.extend([&c.effort, &c.disruption, &c.risk].into_iter().flatten().cloned());
        let what = of(Some(&c.change), c.resource.as_deref());
        item(&mut out, i, m.amount(c.saving_per_month), &what, details, o);
    }
    let rest = &s.changes[shown..];
    if !rest.is_empty() {
        let sum: f64 = rest.iter().map(|c| c.saving_per_month).sum();
        out.push(
            Line::new()
                .ink(" ".repeat(4))
                .bold(right(&m.amount(sum), 10))
                .ink(format!("   in {} smaller: {} savings --all", rest.len(), o.bin)),
        );
    }
    if s.changes.is_empty() {
        out.push(Line::text("No change would save anything now."));
    }
    out.push(Line::blank());
    out.push(Line::text(
        "A month at the last 7 days' rate, at list price: the bill may fall by less.",
    ));
    out.push(Line::text(
        "Advice only. The steps for each change are in qloudpulse, under Savings.",
    ));
    out
}

/// Waste: what is paid for and not used, what can be saved of it first.
pub fn waste(w: &Waste, o: &Opts, all: bool) -> Vec<Line> {
    let m = Money(&w.currency);
    let mut out = vec![report_title("Waste", w.day), Line::blank()];
    if w.day.is_none() {
        out.push(Line::text("qloudpulse has worked out no waste in the last weeks."));
        return out;
    }
    out.push(figure(
        m.amount(w.saving_per_month),
        Line::new().ink2("a month can be saved"),
    ));
    for (amount, label) in [
        (
            w.capacity_per_month,
            "a month of capacity could be freed, which alone saves nothing",
        ),
        (w.stranded_per_month, "a month is idle, but something holds it in place"),
        (w.headroom_per_month, "a month is headroom, kept on purpose"),
        (w.not_measured_per_month, "a month could not be judged"),
    ] {
        if amount >= 0.005 {
            out.push(figure(m.amount(amount), Line::new().ink2(label)));
        }
    }
    out.push(Line::blank());
    // The lines something can be done about; --all has the others too.
    let act = w
        .lines
        .iter()
        .take_while(|l| l.saving_per_month >= 0.005 || l.capacity_per_month >= 0.005)
        .count();
    let shown = if all { w.lines.len() } else { act.min(TOP) };
    for (i, l) in w.lines[..shown].iter().enumerate() {
        let (amount, does) = if l.saving_per_month >= 0.005 {
            (l.saving_per_month, Some("can be saved"))
        } else if l.capacity_per_month >= 0.005 {
            (l.capacity_per_month, Some("frees capacity"))
        } else {
            (l.amount_per_month, None)
        };
        let details = [l.category.as_deref(), l.account.as_deref(), does]
            .into_iter()
            .flatten()
            .map(str::to_string)
            .collect();
        let what = of(l.kind.as_deref(), l.resource.as_deref());
        item(&mut out, i, m.amount(amount), &what, details, o);
    }
    let rest = w.lines.len() - shown;
    if rest > 0 {
        out.push(
            Line::new()
                .ink(" ".repeat(17))
                .ink(format!("{rest} more: {} waste --all", o.bin)),
        );
    }
    if w.lines.is_empty() {
        out.push(Line::text("Nothing is paid for and unused."));
    }
    out.push(Line::blank());
    out.push(Line::text(
        "A month at the last 7 days' rate, at list price: the bill may fall by less.",
    ));
    out.push(
        Line::new()
            .ink2("What to change first: ")
            .ink(format!("{} savings", o.bin)),
    );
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
        title("Connections", &[format!("checked {}", o.clock.time(c.at))]),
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
        let name = if conn.name.is_empty() {
            &conn.reference
        } else {
            &conn.name
        };
        out.push(l.ink(pad(name, status_col - used)).role(role, word).head(i));
        let when = match conn.status {
            Status::Receiving | Status::Failing => conn.latest.map(|t| format!("last data {}", o.clock.time(t))),
            Status::Checked => conn.checked_at.map(|t| format!("key checked {}", o.clock.time(t))),
            Status::Waiting => conn.since.map(|t| format!("connected {}", o.clock.time(t))),
            Status::Unknown => None,
        };
        if let Some(w) = when {
            out.push(Line::new().ink(" ".repeat(status_col)).ink2(w).detail(i));
        }
        if conn.details.is_empty()
            && let Some(p) = &conn.problem
        {
            out.push(Line::new().ink(format!("    {}", problem_words(p))).detail(i));
        }
        for d in &conn.details {
            out.push(Line::new().ink(format!("    {}", o.cmd(d))).detail(i));
        }
        if conn.fix.is_none() && conn.status == Status::Failing {
            out.push(
                Line::new()
                    .ink("    ")
                    .role(Role::Accent, "Fix: ")
                    .ink("set it up again in qloudpulse, then follow it with")
                    .detail(i),
            );
            out.push(
                Line::new()
                    .ink(format!(
                        "      {} connections watch {} --account {}",
                        o.bin, conn.provider, conn.reference
                    ))
                    .detail(i),
            );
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
            && let Some(last) = conn.latest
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
    // Each provider once, though it may have several accounts or clusters.
    let of = |f: fn(Status) -> bool| -> Vec<String> {
        let mut list: Vec<String> = Vec::new();
        for x in sorted.iter().filter(|x| f(x.status)) {
            let n = Provider::name(&x.provider);
            if !list.contains(&n) {
                list.push(n);
            }
        }
        list
    };
    for name in of(|s| s == Status::Failing) {
        out.push(Line::text(format!(
            "{name} has failed, so its cost stops at the last read."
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

/// What a connection's `problem` word means, for people.
pub fn problem_words(p: &str) -> String {
    match p {
        "refused" => "The provider refuses qloudpulse's access: the key or role was removed or changed.".into(),
        "paused" => "The connection is paused in qloudpulse.".into(),
        "stopped" => "It has stopped sending data.".into(),
        "silent" => "Nothing has arrived from it lately.".into(),
        other => format!("The connection check says: {other}."),
    }
}

fn what_is(w: &Watch) -> String {
    let kind = match w.provider.as_str() {
        "aws" => "account",
        "kubernetes" => "cluster",
        _ => "connection",
    };
    if w.name.is_empty() || w.name == w.reference {
        format!("{} {kind} {}", Provider::name(&w.provider), w.reference)
    } else {
        format!("{} {kind} {} ({})", Provider::name(&w.provider), w.name, w.reference)
    }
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
            .bold(format!("Watching {}", what_is(w)))
            .ink2(format!(" · {stop}")),
        Line::blank(),
    ]
}

/// A step's words once done, and while it is being waited for.
fn step_words(collect: Option<&str>, name: &str) -> (String, String) {
    let (done, waiting) = match (collect, name) {
        (None, "connected") => ("Connected", "Connecting"),
        (None, "credential_checked") => ("Access checked: it can be read", "Checking access"),
        (None, "first_figure") => (
            "First figure in",
            "Waiting for the first figure, usually within the hour",
        ),
        (Some(_), "connected") => ("Collect source connected", "Waiting for the collect source to connect"),
        (Some(_), "role_works") => ("The collect source's role works", "Checking the collect source's role"),
        (Some(_), "bundle_sent") => (
            "Bill bundle sent",
            "Waiting for the collect source to send a bill bundle",
        ),
        (Some(_), "bundle_received") => ("Bill bundle received", "Waiting for the bill bundle"),
        (Some(_), "bundle_read") => ("Bill bundle read", "Reading the bill bundle"),
        (Some(_), "figures_ready") => ("Figures ready", "Working out the figures"),
        (_, other) => {
            let words = other.replace('_', " ");
            return (format!("{words}: done"), format!("Waiting: {words}"));
        }
    };
    match collect {
        Some(id) if name == "connected" => (format!("{done}: {id}"), format!("{waiting}: {id}")),
        _ => (done.to_string(), waiting.to_string()),
    }
}

/// What a watch has printed so far, so each read only adds the lines that are new.
#[derive(Debug, Default)]
pub struct WatchLog {
    done: Vec<String>,
    waiting: Option<String>,
    failed: bool,
}

impl WatchLog {
    /// The lines this read adds: steps done since the last, what it now waits for, and a failure once.
    pub fn next(&mut self, w: &Watch, o: &Opts) -> Vec<Line> {
        let mut out = Vec::new();
        let steps = w.steps.iter().map(|s| (None, s)).chain(
            w.collect
                .iter()
                .flat_map(|c| c.steps.iter().map(move |s| (Some(c.source_id.as_str()), s))),
        );
        let mut pending = None;
        for (collect, s) in steps {
            let key = format!("{}/{}", collect.unwrap_or(""), s.name);
            let (done, waiting) = step_words(collect, &s.name);
            if s.done {
                if !self.done.contains(&key) {
                    self.done.push(key);
                    out.push(
                        Line::new()
                            .role(Role::Good, "✓ ")
                            .ink2(format!("{}  ", o.clock.seconds(s.at.unwrap_or(w.at))))
                            .ink(done),
                    );
                }
            } else if pending.is_none() {
                pending = Some(waiting);
            }
        }
        if w.status == Status::Failing && !self.failed {
            self.failed = true;
            let why = w.problem.as_deref().map(problem_words).unwrap_or_default();
            out.push(
                Line::new()
                    .role(Role::Bad, "✗ ")
                    .ink2(format!("{}  ", o.clock.seconds(w.at)))
                    .ink(format!("Failed. {why}").trim_end().to_string()),
            );
        } else if !w.done
            && let Some(p) = pending
            && self.waiting.as_ref() != Some(&p)
        {
            out.push(
                Line::new()
                    .role(Role::Caution, "… ")
                    .ink2(format!("{}  ", o.clock.seconds(w.at)))
                    .ink(&p),
            );
            self.waiting = Some(p);
        }
        out
    }
}

/// The end of a watch: it is receiving, or checked.
pub fn watch_end(w: &Watch, o: &Opts) -> Vec<Line> {
    let mut first = format!("{} is connected.", what_is(w));
    if let Some(t) = w.latest {
        first.push_str(&format!(" Its newest data is from {}.", o.clock.time(t)));
    }
    vec![
        Line::blank(),
        Line::text(first),
        Line::text("Its cost is on the Overview, and in Cost now once the bill has the day."),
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
    fn changes_from_the_bill_say_what_moved_and_not_why() {
        let mut c = demo::changes();
        c.other_currencies = vec!["EUR".into()];
        for x in &mut c.causes {
            (x.trend, x.started, x.event, x.owner, x.action) = (None, None, None, None, None);
        }
        c.causes[0] = Cause {
            amount: -50.0,
            what: "AmazonS3, us-east-1".into(),
            provider: Some("aws".into()),
            before: Some(50.0),
            after: Some(0.0),
            ..c.causes[0].clone()
        };
        let t = text(&changes(&c, &Opts::default(), false));
        assert!(
            t.contains("-$50.00   AmazonS3, us-east-1\n                 AWS · $50.00 → $0.00\n"),
            "{t}"
        );
        assert!(
            t.contains("Cost rose $1,412.80 this week. The largest rise is NAT gateway data, us-west-2."),
            "{t}"
        );
        assert!(t.contains("amounts in EUR, left out here"));
        assert!(t.contains("what moved, not why"));
        assert!(!t.to_lowercase().contains("since"), "{t}");

        c.causes.truncate(4);
        (c.from, c.baseline_from) = (c.to, c.baseline_to);
        let t = text(&changes(&c, &Opts::default(), false));
        assert!(t.starts_with("What changed · 18 Dec against 11 Dec 2026, UTC"), "{t}");
        assert!(t.contains(" in 1 day, ") && t.contains("   1 smaller change: "), "{t}");

        (c.before, c.after) = (0.0, 0.0);
        c.causes.clear();
        assert!(text(&changes(&c, &Opts::default(), false)).contains("The bill has no cost in either period."));
    }

    #[test]
    fn savings_lead_with_the_figure_and_sum_the_rest() {
        let s = demo::savings();
        assert!((s.changes.iter().map(|c| c.saving_per_month).sum::<f64>() - s.saving_per_month).abs() < 0.005);
        let t = text(&savings(&s, &Opts::default(), false));
        assert!(t.starts_with("Savings · worked out 19 Dec 2026, UTC\n\n$2,828.05    a month could be saved, by 33 changes\n$1,940.00    a month is saved by 12 changes already made\n"), "{t}");
        assert!(t.contains("2      $864.20   Same size on Graviton: api nodes\n                 production · 10 changes · Planned · Brief restart · Medium risk"), "{t}");
        assert!(
            t.contains("$66.25   in 2 smaller: qloudpulse-term savings --all"),
            "{t}"
        );
        let all = text(&savings(&s, &Opts::default(), true));
        assert!(all.contains("Release idle Elastic IPs") && !all.contains("smaller"));
        for l in t.lines().chain(all.lines()) {
            assert!(l.chars().count() <= 80, "over 80 columns: {l}");
        }
        let none = Savings { day: None, ..s };
        assert!(text(&savings(&none, &Opts::default(), false)).contains("no savings in the last weeks"));
    }

    #[test]
    fn waste_keeps_what_can_be_saved_apart() {
        let mut w = demo::waste();
        let sum = |f: fn(&WasteLine) -> f64| w.lines.iter().map(f).sum::<f64>();
        assert!((sum(|l| l.saving_per_month) - w.saving_per_month).abs() < 0.005);
        assert!((sum(|l| l.capacity_per_month) - w.capacity_per_month).abs() < 0.005);
        let t = text(&waste(&w, &Opts::default(), false));
        assert!(
            t.contains("$246.25      a month can be saved\n$612.40      a month of capacity could be freed"),
            "{t}"
        );
        assert!(!t.contains("could not be judged"), "a zero is left out");
        assert!(t.contains("Unused · production · can be saved"));
        assert!(!t.contains("Left over beside CPU"), "nothing to do about it");
        assert!(t.contains("2 more: qloudpulse-term waste --all"));
        assert!(text(&waste(&w, &Opts::default(), true)).contains("$388.00   Left over beside CPU: eks-prod/general"));

        w.lines[0].resource = Some("x".repeat(200));
        let long = text(&waste(&w, &Opts::default(), false));
        assert!(long.lines().all(|l| l.chars().count() <= 80), "{long}");
        let plain = Opts {
            plain: true,
            ..Opts::default()
        };
        assert!(
            text(&waste(&w, &plain, false)).contains(&"x".repeat(200)),
            "piped text stays whole"
        );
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
        assert!(t.contains("last data 11:00 UTC"));
        assert!(t.contains("key checked 06:00 UTC"));
        assert!(t.contains("Datadog's cost stops at 11:00 UTC, the last read that worked."));
        assert!(t.contains("Datadog has failed, so its cost stops at the last read.\nAWS and Azure are connected. Kubernetes waits for its first data."), "{t}");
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
    fn watch_only_adds_lines() {
        let o = Opts::default();
        let mut log = WatchLog::default();
        let mut lines = watch_header(&demo::watch("444455556666", 1), true);
        for tick in 1..=4 {
            lines.extend(log.next(&demo::watch("444455556666", tick), &o));
        }
        lines.extend(watch_end(&demo::watch("444455556666", 4), &o));
        let t = text(&lines);
        assert!(
            t.starts_with("Watching AWS account staging (444455556666) · q stops watching, not the connection"),
            "{t}"
        );
        assert!(t.contains("✓ 14:05:02  Connected\n… 14:05:10  Checking access\n✓ 14:05:04  Access checked: it can be read\n… 14:05:10  Waiting for the first figure"), "{t}");
        assert_eq!(
            t.matches("Waiting for the first figure").count(),
            1,
            "a wait is said once"
        );
        assert!(t.contains("✓ 14:48:40  First figure in"));
        assert!(t.contains("AWS account staging (444455556666) is connected. Its newest data is from 14:00 UTC."));
    }

    #[test]
    fn a_failed_connection_is_said_once_with_its_problem() {
        let mut w = demo::watch("1", 2);
        w.status = Status::Failing;
        w.problem = Some("refused".into());
        let mut log = WatchLog::default();
        let o = Opts::default();
        let t = text(&log.next(&w, &o)) + &text(&log.next(&w, &o));
        assert_eq!(t.matches("✗").count(), 1, "{t}");
        assert!(t.contains("Failed. The provider refuses qloudpulse's access"));
    }

    #[test]
    fn cost_from_the_api_says_what_it_lacks() {
        let mut c = demo::cost();
        c.company = None;
        c.updated_at = None;
        c.through = Some(jiff::civil::date(2026, 12, 18));
        c.forecast = None;
        c.other_currencies = vec!["EUR".into(), "SEK".into()];
        c.providers[2].problem.as_mut().unwrap().last_read = None;
        let t = text(&cost(&c, &Opts::default()));
        assert!(t.starts_with("Cost · 1-19 Dec 2026, UTC · bill in to 18 Dec\n"), "{t}");
        assert!(!t.contains("forecast for"));
        assert!(t.contains("! Connection failed: qloudpulse-term connections"));
        assert!(t.contains("amounts in EUR and SEK, left out here"));
        assert!(t.contains("no forecast yet: qloudpulse-term --demo shows one."));
        assert!(!t.contains("See why"));
    }

    #[test]
    fn rows_are_marked_for_the_full_screen_view() {
        use crate::text::RowPart;
        let lines = connections(&demo::connections(), &Opts::default());
        let heads = lines.iter().filter(|l| matches!(l.row, Some(RowPart::Head(_)))).count();
        assert_eq!(heads, 4);
    }
}
