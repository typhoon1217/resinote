//! What the window looks like: the state now, the codes, and the settings, each on a page.

use crate::system::tr;
use crate::{LOGIN_COPIED, Main, REDEEM_PAGE, TIP_PAGE, Tab};
use gpui::{
    AnyElement, ClickEvent, ClipboardItem, Context, Div, ElementId, FontWeight, SharedString, Window, div, prelude::*,
    px, relative, rgb,
};
use resinote_core::api::{Notes, Role};
use resinote_core::codes::Offer;
use resinote_core::now;
use resinote_core::redeem::{Attempts, Outcome};
use resinote_core::state::{Account, Login, Prefs, Watch};
use std::sync::atomic::Ordering;

const BACK: u32 = 0x11131a;
const CARD: u32 = 0x1a1d27;
const OVER: u32 = 0x222633;
const LINE: u32 = 0x282d3b;
const TEXT: u32 = 0xeef0f6;
const SOFT: u32 = 0xa3aabd;
const BLUE: u32 = 0x6cb2ff;
const JADE: u32 = 0x5fd0a2;
const GOLD: u32 = 0xeec06a;
const RED: u32 = 0xf28585;
const VIOLET: u32 = 0xb79cf5;

type Pick = fn(&mut Prefs) -> &mut Watch;

fn until(at: i64) -> String {
    let minutes = (at - now() + 59).max(0) / 60;
    let (d, h, m) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
    match (d, h, m) {
        (0, 0, m) => format!("{m}{}", tr(" min", "분")),
        (0, h, 0) => format!("{h}{}", tr(" h", "시간")),
        (0, h, m) => format!("{h}{} {m}{}", tr(" h", "시간"), tr(" min", "분")),
        (d, 0, _) => format!("{d}{}", tr(" d", "일")),
        (d, h, _) => format!("{d}{} {h}{}", tr(" d", "일"), tr(" h", "시간")),
    }
}

/// "14:20", with the day in front if it is not today
fn clock(at: i64) -> String {
    let zone = jiff::tz::TimeZone::system();
    let time = jiff::Timestamp::from_second(at).unwrap_or_default().to_zoned_datetime(zone.clone());
    let today = jiff::Timestamp::now().to_zoned_datetime(zone).date();
    match today.tomorrow() {
        _ if time.date() == today => time.strftime("%H:%M").to_string(),
        Ok(next) if time.date() == next => format!("{} {}", tr("tomorrow", "내일"), time.strftime("%H:%M")),
        _ => time.strftime("%m/%d %H:%M").to_string(),
    }
}

fn ago(at: i64) -> String {
    match (now() - at) / 60 {
        ..=0 => tr("Updated just now", "방금 갱신").into(),
        m @ 1..60 => tr("Updated {} min ago", "{}분 전 갱신").replace("{}", &m.to_string()),
        _ => format!("{} {}", tr("Updated", "갱신"), clock(at)),
    }
}

/// "Primogem*60" as people say it
fn reward(text: &str) -> String {
    let (name, count) = text.rsplit_once('*').unwrap_or((text, ""));
    let name = name.trim().trim_matches('"');
    let name = match name {
        "Primogem" => tr("Primogem", "원석"),
        "Mora" => tr("Mora", "모라"),
        "Hero's Wit" => tr("Hero's Wit", "대영웅의 경험"),
        "Adventurer's Experience" => tr("Adventurer's Experience", "모험가의 경험"),
        "Mystic Enhancement Ore" => tr("Mystic Enhancement Ore", "정제용 마법 광물"),
        "Fine Enhancement Ore" => tr("Fine Enhancement Ore", "정제용 좋은 광물"),
        other => other,
    };
    if count.is_empty() { name.to_owned() } else { format!("{name} ×{count}") }
}

fn small(text: impl Into<SharedString>) -> Div {
    div().text_size(px(12.5)).text_color(rgb(SOFT)).child(text.into())
}

fn card() -> Div {
    div().flex().flex_col().min_w_0().rounded_xl().bg(rgb(CARD)).border_1().border_color(rgb(LINE))
}

fn bar(part: f32, color: u32) -> Div {
    let fill = div().h_full().w(relative(part.clamp(0.0, 1.0))).rounded_full().bg(rgb(color));
    div().h(px(6.0)).w_full().rounded_full().bg(rgb(LINE)).child(fill)
}

fn warning(text: impl Into<SharedString>) -> AnyElement {
    div()
        .px_4()
        .py_3()
        .rounded_xl()
        .bg(rgb(0x33222a))
        .border_1()
        .border_color(rgb(0x5a333d))
        .text_color(rgb(RED))
        .child(text.into())
        .into_any_element()
}

fn heading(text: &'static str, note: impl Into<SharedString>) -> AnyElement {
    div()
        .flex()
        .items_baseline()
        .justify_between()
        .gap_4()
        .pt_3()
        .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child(text))
        .child(small(note))
        .into_any_element()
}

/// Which list a code belongs in, and what is said about it
struct Verdict {
    group: usize,
    label: &'static str,
    color: u32,
    why: String,
}

fn judge(o: &Offer, tried: &Attempts, region: Option<&str>, today: &str) -> Verdict {
    let of = |want: Outcome| o.codes.iter().find_map(|c| tried.get(c).filter(|a| a.outcome == want));
    let refused = o.codes.iter().all(|c| tried.get(c).is_some_and(|a| a.outcome == Outcome::Refused));
    let (group, label, color, why) = if let Some(a) = of(Outcome::Redeemed) {
        (1, tr("Redeemed", "신청 완료"), JADE, clock(a.at))
    } else if of(Outcome::Already).is_some() {
        (1, tr("Used before", "이미 사용함"), SOFT, String::new())
    } else if refused {
        (2, tr("Not accepted", "신청 불가"), RED, tried[&o.codes[0]].message.clone())
    } else if region.is_some_and(|r| !o.is_for(r)) {
        let why = if o.servers == "CN" { tr("China only", "중국 서버 전용").into() } else { o.servers.clone() };
        (2, tr("Other server", "다른 서버용"), SOFT, why)
    } else if o.is_over(today) {
        (2, tr("Expired", "기간 만료"), SOFT, o.until.clone().unwrap_or_default())
    } else if let Some(a) = of(Outcome::Later) {
        (0, tr("Trying again", "재시도 예정"), GOLD, format!("{} · {}", clock(a.next), a.message))
    } else {
        (0, tr("Waiting", "신청 대기"), BLUE, String::new())
    };
    Verdict { group, label, color, why }
}

impl Main {
    /// The account just clicked, also before the worker has followed
    pub fn chosen(&self) -> Option<&Role> {
        let of = |uid: Option<&String>| self.state.roles.iter().find(|r| Some(&r.uid) == uid);
        of(self.config.uid.as_ref()).or(of(self.state.uid.as_ref()))
    }

    fn prefs(&self) -> &Prefs {
        self.config.prefs(self.chosen().map(|r| r.uid.as_str()))
    }

    fn account(&self) -> Option<&Account> {
        self.state.accounts.get(&self.chosen()?.uid)
    }

    fn judged(&self) -> Vec<(&Offer, Verdict)> {
        let (role, none) = (self.chosen(), Attempts::new());
        let tried = role.and_then(|r| self.state.attempts.get(&r.uid)).unwrap_or(&none);
        let today = jiff::Timestamp::now().strftime("%Y-%m-%d").to_string();
        let region = role.map(|r| r.region.as_str());
        self.state.offers.iter().map(|o| (o, judge(o, tried, region, &today))).collect()
    }

    fn button(
        &self,
        id: &'static str,
        label: &'static str,
        main: bool,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        div()
            .id(id)
            .flex_none()
            .px_4()
            .py_2()
            .rounded_lg()
            .cursor_pointer()
            .map(|d| {
                if main {
                    d.bg(rgb(BLUE)).text_color(rgb(BACK)).font_weight(FontWeight::SEMIBOLD).hover(|d| d.opacity(0.9))
                } else {
                    d.bg(rgb(OVER)).hover(|d| d.bg(rgb(LINE)))
                }
            })
            .child(label)
            .on_click(cx.listener(move |m, _: &ClickEvent, _, cx| act(m, cx)))
            .into_any_element()
    }

    fn switch(
        &self,
        id: impl Into<ElementId>,
        on: bool,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, bool, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        div()
            .id(id)
            .flex()
            .flex_none()
            .w(px(44.0))
            .h(px(26.0))
            .p(px(3.0))
            .rounded_full()
            .bg(rgb(if on { BLUE } else { 0x3a4052 }))
            .when(on, |d| d.justify_end())
            .cursor_pointer()
            .child(div().size(px(20.0)).rounded_full().bg(rgb(if on { 0xffffff } else { SOFT })))
            .on_click(cx.listener(move |m, _: &ClickEvent, _, cx| act(m, !on, cx)))
            .into_any_element()
    }

    /// One of a few, side by side
    fn choice<T: Clone + PartialEq + 'static>(
        &self,
        id: &'static str,
        now: Option<T>,
        all: Vec<(T, SharedString)>,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, T, &mut Context<Self>) + Clone + 'static,
    ) -> AnyElement {
        div()
            .flex()
            .flex_none()
            .p(px(3.0))
            .rounded_lg()
            .bg(rgb(BACK))
            .children(all.into_iter().enumerate().map(|(i, (value, label))| {
                let (chosen, act) = (now.as_ref() == Some(&value), act.clone());
                div()
                    .id((id, i))
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .map(|d| {
                        if chosen {
                            d.bg(rgb(LINE)).font_weight(FontWeight::SEMIBOLD)
                        } else {
                            d.text_color(rgb(SOFT)).hover(|d| d.text_color(rgb(TEXT)))
                        }
                    })
                    .child(label)
                    .on_click(cx.listener(move |m, _: &ClickEvent, _, cx| act(m, value.clone(), cx)))
            }))
            .into_any_element()
    }

    /// A line of the settings
    fn row(&self, first: bool, title: &'static str, hint: impl Into<SharedString>, control: AnyElement) -> AnyElement {
        let hint = hint.into();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .px_5()
            .py_3()
            .when(!first, |d| d.border_t_1().border_color(rgb(LINE)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(150.0))
                    .child(title)
                    .when(!hint.is_empty(), |d| d.child(small(hint))),
            )
            .child(control)
            .into_any_element()
    }

    // ---- top ----

    fn top(&self, cx: &mut Context<Self>) -> AnyElement {
        let tabs = vec![
            (Tab::Now, tr("Now", "현황").into()),
            (Tab::Codes, tr("Codes", "리딤코드").into()),
            (Tab::Settings, tr("Settings", "설정").into()),
        ];
        let tabs = self.choice("tab", Some(self.tab), tabs, cx, |m, tab, cx| {
            m.tab = tab;
            cx.notify();
        });
        div()
            .flex()
            .flex_none()
            .justify_center()
            .border_b_1()
            .border_color(rgb(LINE))
            .bg(rgb(CARD))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .w_full()
                    .max_w(px(860.0))
                    .px_6()
                    .py_3()
                    .child(tabs)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .children(self.account().and_then(|a| a.notes.as_ref()).map(|n| small(ago(n.at))))
                            .child(self.button("refresh", tr("Refresh", "새로고침"), false, cx, |m, cx| {
                                m.set(cx, |c| c.refresh += 1)
                            })),
                    ),
            )
            .into_any_element()
    }

    fn accounts(&self, cx: &mut Context<Self>) -> AnyElement {
        let chosen = self.chosen().map(|r| r.uid.clone());
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .children(self.state.roles.iter().enumerate().map(|(i, r)| {
                let (uid, on) = (r.uid.clone(), Some(&r.uid) == chosen.as_ref());
                let server = match r.region.as_str() {
                    "os_asia" => tr("Asia", "아시아"),
                    "os_usa" => tr("America", "아메리카"),
                    "os_euro" => tr("Europe", "유럽"),
                    "os_cht" => "TW/HK/MO",
                    _ => "",
                };
                div()
                    .id(("role", i))
                    .flex()
                    .flex_col()
                    .px_4()
                    .py_2()
                    .rounded_xl()
                    .border_1()
                    .cursor_pointer()
                    .map(|d| {
                        if on {
                            d.bg(rgb(0x1d2a3d)).border_color(rgb(BLUE))
                        } else {
                            d.bg(rgb(CARD)).border_color(rgb(LINE)).hover(|d| d.bg(rgb(OVER)))
                        }
                    })
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(r.nickname.clone()))
                    .child(small(format!("{server} · Lv.{}", r.level)))
                    .on_click(cx.listener(move |m, _: &ClickEvent, _, cx| {
                        m.set(cx, |c| c.uid = Some(uid.clone()));
                    }))
            }))
            .into_any_element()
    }

    fn login(&self, cx: &mut Context<Self>) -> AnyElement {
        let open = self.logging_in.clone();
        let hint = if open.is_some() && cfg!(target_os = "macos") {
            // closing the last window does not end a program there
            tr(
                "Log in in the browser window that opened, then quit that browser with ⌘Q. resinote does the rest.",
                "새로 열린 브라우저 창에서 로그인한 뒤, ⌘Q로 그 브라우저를 종료해 주세요. 나머지는 자동으로 연결됩니다.",
            )
        } else if open.is_some() {
            tr(
                "Log in in the browser window that opened, then close that window. resinote does the rest.",
                "새로 열린 브라우저 창에서 로그인한 뒤, 그 창을 닫아 주세요. 나머지는 자동으로 연결됩니다.",
            )
        } else {
            tr(
                "Opens HoYoLAB in a separate browser window. Log in there with Google or whatever you use.",
                "별도 브라우저 창에서 HoYoLAB을 엽니다. Google 등 평소 쓰는 방법으로 로그인하면 됩니다.",
            )
        };
        let buttons = match open {
            Some(cancel) => vec![self.button("cancel", tr("Cancel", "취소"), false, cx, move |_, _| {
                cancel.store(true, Ordering::Relaxed)
            })],
            None => vec![
                self.button("log-in", tr("Log in to HoYoLAB", "HoYoLAB 로그인"), true, cx, Self::log_in),
                self.button("paste", tr("Paste a cookie", "쿠키 붙여넣기"), false, cx, Self::paste_login),
            ],
        };
        card()
            .gap_3()
            .p_6()
            .child(
                div()
                    .text_size(px(19.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Connect HoYoLAB", "HoYoLAB 연결")),
            )
            .child(hint)
            .child(small(tr(
                "resinote never sees your password. The login stays in this computer's keyring and goes to HoYoverse only.",
                "비밀번호는 resinote에 전달되지 않습니다. 로그인 정보는 이 컴퓨터의 키링에만 저장되고 호요버스에만 전송됩니다.",
            )))
            .child(div().flex().flex_wrap().gap_2().pt_1().children(buttons))
            .into_any_element()
    }

    // ---- now ----

    fn resin(&self, n: &Notes) -> AnyElement {
        let resin = n.resin_now(now());
        let full = resin >= n.resin_max;
        let color = if full || resin >= self.prefs().resin_at { GOLD } else { BLUE };
        let when = if full {
            div().text_color(rgb(GOLD)).child(tr("Full", "가득 찼습니다"))
        } else {
            div()
                .flex()
                .flex_col()
                .items_end()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(until(n.resin_full_at)))
                .child(small(format!("{} {}", clock(n.resin_full_at), tr("full", "가득 참"))))
        };
        card()
            .gap_4()
            .p_6()
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .child(
                        div().flex().flex_col().gap_1().child(small(tr("Original Resin", "오리지널 레진"))).child(
                            div()
                                .flex()
                                .items_baseline()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(46.0))
                                        .line_height(relative(1.05))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(if color == GOLD { GOLD } else { TEXT }))
                                        .child(resin.to_string()),
                                )
                                .child(
                                    div().text_size(px(18.0)).text_color(rgb(SOFT)).child(format!("/ {}", n.resin_max)),
                                ),
                        ),
                    )
                    .child(when),
            )
            .child(bar(resin as f32 / n.resin_max.max(1) as f32, color).h(px(10.0)))
            .into_any_element()
    }

    fn tile(&self, title: &'static str, value: String, hint: String, ready: bool, foot: Option<Div>) -> AnyElement {
        card()
            .flex_1()
            .min_w(px(170.0))
            .gap_1()
            .p_5()
            .when(ready, |d| d.border_color(rgb(0x6b5a35)))
            .child(small(title))
            .child(
                div()
                    .text_size(px(21.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(if ready { GOLD } else { TEXT }))
                    .child(value),
            )
            .child(small(hint))
            .children(foot.map(|f| div().pt_2().child(f)))
            .into_any_element()
    }

    fn tiles(&self, n: &Notes) -> Vec<AnyElement> {
        let (t, c, mut tiles) = (now(), self.prefs(), Vec::new());
        if c.realm.on {
            let full = n.realm_max > 0 && t >= n.realm_full_at;
            let coins = if full { n.realm_max } else { n.realm };
            tiles.push(self.tile(
                tr("Realm Currency", "선계 주화"),
                format!("{coins} / {}", n.realm_max),
                if full {
                    tr("Full, time to collect", "가득 참 · 수령하세요").into()
                } else {
                    format!("{} {}", until(n.realm_full_at), tr("until full", "후 가득 참"))
                },
                full,
                Some(bar(coins as f32 / n.realm_max.max(1) as f32, if full { GOLD } else { JADE })),
            ));
        }
        if c.expeditions.on {
            let (done, out) = (n.expeditions_done(t), n.expeditions.len());
            let last = n.expeditions.iter().filter(|&&at| at > t).max();
            // one piece for each, filled when it is back
            let pieces = (0..n.expeditions_max.max(out as i64) as usize).map(|i| {
                let color = if i < done { GOLD } else if i < out { VIOLET } else { LINE };
                div().flex_1().h(px(6.0)).rounded_full().bg(rgb(color))
            });
            tiles.push(self.tile(
                tr("Expeditions", "탐사 파견"),
                format!("{done} / {out} {}", tr("back", "완료")),
                match last {
                    Some(&at) => format!("{} {}", until(at), tr("until all are back", "후 모두 완료")),
                    None if out == 0 => tr("Nobody is out", "보낸 캐릭터가 없습니다").into(),
                    None => tr("All are back", "모두 완료 · 수령하세요").into(),
                },
                last.is_none(),
                Some(div().flex().gap_1().children(pieces)),
            ));
        }
        if c.transformer.on {
            let ready = n.transformer_at.is_some_and(|at| at <= t);
            // it takes a week
            let part = n.transformer_at.map_or(0.0, |at| 1.0 - (at - t) as f32 / (7.0 * 86400.0));
            tiles.push(self.tile(
                tr("Parametric Transformer", "매개변수 물질 변환기"),
                match n.transformer_at {
                    None => tr("Not obtained", "없음").into(),
                    Some(_) if ready => tr("Ready", "사용 가능").into(),
                    Some(at) => until(at),
                },
                match n.transformer_at {
                    Some(at) if !ready => format!("{} {}", clock(at), tr("ready", "사용 가능")),
                    Some(_) => tr("Can be used now", "지금 쓸 수 있습니다").into(),
                    None => tr("This account has none", "이 계정에는 없습니다").into(),
                },
                ready,
                Some(bar(part, if ready { GOLD } else { VIOLET })),
            ));
        }
        tiles
    }

    fn page_now(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (s, account) = (&self.state, self.account());
        // of the login, or else of this account
        let problem = s.notes_problem.as_ref().or(account.and_then(|a| a.notes_problem.as_ref()));
        let mut page: Vec<AnyElement> = problem.cloned().map(warning).into_iter().collect();
        if s.login != Login::Good {
            page.push(self.login(cx));
        }
        if let Some(n) = account.and_then(|a| a.notes.as_ref()) {
            if self.prefs().resin.on {
                page.push(self.resin(n));
            }
            page.push(div().flex().flex_wrap().gap_3().children(self.tiles(n)).into_any_element());
            let tasks = if n.tasks_claimed {
                tr("Reward claimed", "추가 보상까지 받음")
            } else if n.tasks >= n.tasks_max {
                tr("Collect the reward from Katheryne", "캐서린에게 추가 보상을 받으세요")
            } else {
                tr("Not finished today", "오늘 의뢰가 남았습니다")
            };
            page.push(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(self.tile(
                        tr("Daily Commissions", "일일 의뢰"),
                        format!("{} / {}", n.tasks, n.tasks_max),
                        tasks.into(),
                        !n.tasks_claimed && n.tasks >= n.tasks_max,
                        None,
                    ))
                    .child(self.tile(
                        tr("Weekly Bosses", "주간 보스"),
                        format!("{} / {}", n.bosses_left, n.bosses_max),
                        tr("half-price claims left", "반값 횟수 남음").into(),
                        false,
                        None,
                    ))
                    .into_any_element(),
            );
        } else if s.login == Login::Good && self.prefs().notes_every().is_none() {
            page.push(warning(tr("Everything is switched off in the settings.", "설정에서 모든 항목이 꺼져 있습니다.")));
        } else if s.login == Login::Good && problem.is_none() {
            page.push(card().p_6().child(small(tr("Reading from HoYoLAB…", "HoYoLAB에서 읽는 중…"))).into_any_element());
        }
        let count = |g: usize| self.judged().iter().filter(|(_, v)| v.group == g).count();
        let codes = if self.prefs().codes.on {
            let waiting = count(0);
            if waiting > 0 {
                format!("{waiting}{}", tr(" waiting", "개 신청 대기"))
            } else {
                format!("{} · {}{}", tr("Nothing new", "새 코드 없음"), count(1), tr(" done", "개 처리됨"))
            }
        } else {
            tr("Off", "자동 신청 꺼짐").into()
        };
        page.push(
            card()
                .id("codes-link")
                .flex_row()
                .items_center()
                .justify_between()
                .px_5()
                .py_4()
                .cursor_pointer()
                .hover(|d| d.bg(rgb(OVER)))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(tr("Promo codes", "리딤코드")))
                .child(small(format!("{codes}  ›")))
                .on_click(cx.listener(|m, _: &ClickEvent, _, cx| {
                    m.tab = Tab::Codes;
                    cx.notify();
                }))
                .into_any_element(),
        );
        page
    }

    // ---- codes ----

    fn offer(&self, first: bool, o: &Offer, v: &Verdict, cx: &mut Context<Self>) -> AnyElement {
        let code = o.codes[0].clone();
        let copied = self.copied.as_ref() == Some(&code);
        let more = (o.codes.len() > 1).then(|| small(format!("+{}", o.codes.len() - 1)));
        let rewards: Vec<String> = o.rewards.split(';').filter(|r| !r.trim().is_empty()).map(reward).collect();
        let id = SharedString::from(format!("offer-{code}"));
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .px_5()
            .py_3()
            .when(!first, |d| d.border_t_1().border_color(rgb(LINE)))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(OVER)))
            .on_click(cx.listener(move |m, _: &ClickEvent, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
                m.copied = Some(code.clone());
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap_2()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(o.codes[0].clone()))
                            .children(more)
                            .when(copied, |d| {
                                d.child(div().text_size(px(12.5)).text_color(rgb(JADE)).child(tr("copied", "복사됨")))
                            }),
                    )
                    .when(!rewards.is_empty(), |d| d.child(small(rewards.join("  ·  ")))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .max_w(relative(0.42))
                    .child(div().text_color(rgb(v.color)).child(v.label))
                    .when(!v.why.is_empty(), |d| d.child(small(v.why.clone()))),
            )
            .into_any_element()
    }

    fn page_codes(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (s, watch) = (&self.state, self.prefs().codes);
        let mut page = Vec::new();
        let problem = s.redeem_problem.as_ref().or(self.account().and_then(|a| a.redeem_problem.as_ref()));
        page.extend(problem.cloned().map(warning));
        page.extend(s.offers_problem.clone().map(|e| {
            warning(format!("{} {e}", tr("The code lists cannot be read:", "코드 목록을 읽지 못했습니다:")))
        }));
        if s.login == Login::Good && s.redeem_login == Login::Missing {
            page.push(warning(tr(
                "This login lacks what redeeming needs. Log out in the settings and log in again.",
                "이 로그인에는 코드 신청에 필요한 정보가 없습니다. 설정에서 로그아웃한 뒤 다시 로그인해 주세요.",
            )));
        }
        if s.login != Login::Good || s.redeem_login == Login::Expired {
            page.push(self.login(cx));
        }
        let state = match (watch.on, s.offers_at) {
            (false, _) => tr("Automatic redemption is off", "자동 신청이 꺼져 있습니다").to_owned(),
            (true, 0) => tr("Looking for codes…", "코드를 찾는 중…").to_owned(),
            (true, at) => format!(
                "{} {} · {}",
                tr("Last looked", "마지막 확인"),
                clock(at),
                tr("click a code to copy it", "코드를 누르면 복사됩니다")
            ),
        };
        page.push(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .child(small(state))
                .child(self.button("site", tr("Official redeem page", "공식 교환 페이지"), false, cx, |_, cx| {
                    cx.open_url(REDEEM_PAGE)
                }))
                .into_any_element(),
        );
        let judged = self.judged();
        let titles = [tr("To redeem", "신청할 코드"), tr("Done", "처리된 코드"), tr("Not usable", "쓸 수 없는 코드")];
        for (group, title) in titles.into_iter().enumerate() {
            let of: Vec<_> = judged.iter().filter(|(_, v)| v.group == group).collect();
            if !of.is_empty() {
                page.push(heading(title, of.len().to_string()));
                let rows: Vec<AnyElement> =
                    of.iter().enumerate().map(|(i, (o, v))| self.offer(i == 0, o, v, cx)).collect();
                page.push(card().overflow_hidden().children(rows).into_any_element());
            }
        }
        page
    }

    // ---- settings ----

    fn watch(
        &self,
        (id, title, hint): (&'static str, &'static str, &'static str),
        pick: Pick,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let watch = *pick(&mut self.prefs().clone());
        let mut every: Vec<i64> = vec![10, 30, 60, 180];
        // as written in the file by hand
        if !every.contains(&watch.every) {
            every.push(watch.every);
            every.sort();
        }
        let label = |m: i64| if m % 60 == 0 { format!("{}{}", m / 60, tr(" h", "시간")) } else { format!("{m}{}", tr(" min", "분")) };
        let every = every.into_iter().map(|m| (m, label(m).into())).collect();
        let every = self.choice(id, Some(watch.every), every, cx, move |m, v, cx| m.set_prefs(cx, |c| pick(c).every = v));
        let control = div()
            .flex()
            .items_center()
            .gap_4()
            // off: there is nothing to choose
            .when(watch.on, |d| d.child(every))
            .child(self.switch(SharedString::from(format!("{id}-on")), watch.on, cx, move |m, on, cx| {
                m.set_prefs(cx, |c| pick(c).on = on)
            }))
            .into_any_element();
        self.row(id == "codes" || id == "resin", title, hint, control)
    }

    fn page_settings(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let c = self.prefs();
        let codes = self.watch(
            (
                "codes",
                tr("Redeem new codes", "새 리딤코드 자동 신청"),
                tr("Looks for codes and redeems them", "새 코드를 찾아 바로 신청합니다"),
            ),
            |c| &mut c.codes,
            cx,
        );
        let check_in = self.row(
            false,
            tr("Daily check-in", "HoYoLAB 자동 출석"),
            self.state.check_in_problem.clone().unwrap_or_else(|| match &self.state.checked_in {
                Some(day) => format!("{} {day}", tr("Last:", "마지막 출석:")),
                None => tr("Once a day", "하루 한 번").into(),
            }),
            self.switch("check-in", self.config.auto_check_in, cx, |m, on, cx| m.set(cx, |c| c.auto_check_in = on)),
        );
        let items: [((&'static str, &'static str, &'static str), Pick); 4] = [
            (("resin", tr("Original Resin", "오리지널 레진"), ""), |c| &mut c.resin),
            (("realm", tr("Realm Currency", "선계 주화"), ""), |c| &mut c.realm),
            (("expeditions", tr("Expeditions", "탐사 파견"), ""), |c| &mut c.expeditions),
            (("transformer", tr("Parametric Transformer", "매개변수 물질 변환기"), ""), |c| &mut c.transformer),
        ];
        let items: Vec<AnyElement> = items.into_iter().map(|(what, pick)| self.watch(what, pick, cx)).collect();
        let at = [120, 160, 180, 200].map(|n| (n, SharedString::from(n.to_string()))).to_vec();
        let at = self.choice("resin-at", Some(c.resin_at), at, cx, |m, v, cx| m.set_prefs(cx, |c| c.resin_at = v));
        let several = self.state.roles.len() > 1;
        let mut page = vec![
            heading(tr("Automatic", "자동 실행"), ""),
            card().child(codes).into_any_element(),
            heading(tr("What to watch", "확인할 항목"), tr("off: hidden, and no notification", "끄면 현황과 알림에서 빠집니다")),
            card().children(items).into_any_element(),
            small(tr(
                "HoYoLAB sends these four together, so when one is due all of them are updated.",
                "HoYoLAB이 네 항목을 한꺼번에 보내 주므로, 하나를 확인할 때 나머지도 함께 갱신됩니다.",
            ))
            .into_any_element(),
            heading(tr("Notifications", "알림"), ""),
            card()
                .child(self.row(
                    true,
                    tr("Show notifications", "알림 받기"),
                    tr("For what is switched on above, and redeemed codes", "위에서 켠 항목과 코드 신청 결과"),
                    self.switch("notify", c.notify, cx, |m, on, cx| m.set_prefs(cx, |c| c.notify = on)),
                ))
                .when(c.notify && c.resin.on, |d| {
                    d.child(self.row(false, tr("When resin reaches", "레진이 이만큼 차면"), "", at))
                })
                .into_any_element(),
            heading(tr("App", "앱"), if several { tr("the same for all accounts", "모든 계정에 공통") } else { "" }),
        ];
        let mut app = card().child(self.row(
            true,
            tr("Keep working when closed", "창을 닫아도 계속 실행"),
            tr("Also starts with the computer", "컴퓨터를 켤 때도 함께 시작합니다"),
            self.switch("background", self.config.background, cx, Self::set_background),
        ));
        app = app.child(check_in);
        if self.state.login != Login::Missing {
            let who: Vec<_> = self.state.roles.iter().map(|r| format!("{} · UID {}", r.nickname, r.uid)).collect();
            let who = who.join("\n");
            let out = self.button("logout", tr("Log out", "로그아웃"), false, cx, Self::log_out);
            app = app.child(self.row(false, tr("HoYoLAB account", "HoYoLAB 계정"), who, out));
            let copied = self.copied.as_deref() == Some(LOGIN_COPIED);
            let label = if copied { tr("Copied", "복사됨") } else { tr("Copy login", "로그인 복사") };
            app = app.child(self.row(
                false,
                tr("Move the login to your phone", "휴대폰으로 로그인 옮기기"),
                tr(
                    "Paste it in the phone app. Whoever has it can use your HoYoLAB account, so send it only to yourself.",
                    "휴대폰 앱에서 붙여넣으세요. 이 정보가 있으면 누구나 내 HoYoLAB 계정을 쓸 수 있으니 나에게만 보내세요.",
                ),
                self.button("copy-login", label, false, cx, Self::copy_login),
            ));
        }
        page.push(app.into_any_element());
        page.push(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .pt_2()
                .child(small(tr(
                    "Unofficial fan-made tool, not affiliated with HoYoverse.",
                    "비공식 팬 제작 도구이며 HoYoverse와 관련이 없습니다.",
                )))
                .children(TIP_PAGE.map(|url| {
                    self.button("tip", tr("☕ Buy me a coffee", "☕ 커피 한 잔 후원"), false, cx, move |_, cx| {
                        cx.open_url(url)
                    })
                }))
                .into_any_element(),
        );
        page
    }
}

impl Render for Main {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut page: Vec<AnyElement> = self.problem.clone().map(warning).into_iter().collect();
        if self.state.roles.len() > 1 {
            page.push(self.accounts(cx));
        }
        page.extend(match self.tab {
            Tab::Now => self.page_now(cx),
            Tab::Codes => self.page_codes(cx),
            Tab::Settings => self.page_settings(cx),
        });
        // a page of its own for each, so that each keeps its place
        let id = ("page", self.tab as usize);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BACK))
            .text_color(rgb(TEXT))
            .font_family("Pretendard")
            .text_size(px(14.5))
            .child(self.top(cx))
            .child(
                div().id(id).flex_1().min_h_0().overflow_y_scroll().flex().flex_col().items_center().child(
                    div().flex().flex_none().flex_col().gap_3().w_full().max_w(px(860.0)).px_6().py_5().children(page),
                ),
            )
    }
}
