//! 自定义黑名单 on 小本本: the switch, the automatic line, the list, and the local battles to pick someone from.
use super::*;
use super::notebook::NOTE;
use radar_core::blacklist::{Blacklist, Source};

const PAD: f32 = 16.0;
const HEAD: f32 = 44.0;
const ROW: f32 = 30.0;
const BATTLE: f32 = 32.0;
const PLAYER: f32 = 28.0;

fn people(n: usize) -> String {
    crate::lang::fmt("{} 人", &[&n.to_string()])
}

/// `20261213_215811` -> `12-13 21:58`; anything else as the battle gave its own date and time.
fn when(id: &str, date_time: &str) -> String {
    match (id.get(4..6), id.get(6..8), id.get(9..11), id.get(11..13), id.as_bytes().get(8)) {
        (Some(m), Some(d), Some(h), Some(min), Some(b'_')) => format!("{m}-{d} {h}:{min}"),
        _ => date_time.to_string(),
    }
}

fn mode_name(mode: &str) -> String {
    crate::recent::BattleMode::from_key(mode).map_or_else(|| mode.to_string(), |m| crate::lang::t(m.label()).into_owned())
}

fn account(p: &Player) -> Option<u64> {
    p.account_id.as_deref()?.parse::<u64>().ok().filter(|n| *n > 0)
}

/// One player of an opened local battle: our side, name, ship, 评分, and the button that puts him on the list or
/// takes him off. Returns the row's bottom.
fn player_row(pen: &mut Pen, bl: &Blacklist, p: &Player, ally: bool, v: &View, left: f32, right: f32, y: f32) -> f32 {
    let Some(id) = account(p) else { return y };
    let listed = bl.people.contains_key(&id.to_string());
    let (label, hit) = if listed {
        (crate::lang::t("已拉黑").into_owned(), Hit::BlRemove(id))
    } else {
        (crate::lang::t("拉黑").into_owned(), Hit::BlAdd(id))
    };
    let ink = if listed { (12.0, 600, MUTE) } else { (12.0, 600, if v.hover == Some(hit) { WHITE } else { THEM }) };
    let bw = pen.wide(&label, ink) + 18.0;
    let btn = Rect::new(right - bw, y + 2.0, bw, 22.0);
    let ground = if listed {
        Color { a: if v.hover == Some(hit) { 0.14 } else { 0.07 }, ..INK }
    } else if v.hover == Some(hit) {
        THEM
    } else {
        Color { a: 0.10, ..THEM }
    };
    pen.fill(btn.x, btn.y, btn.w, btn.h, 4.0, ground);
    pen.put(&label, btn.x + btn.w / 2.0, btn.y + base(22.0, 12.0), Align::Center, ink);
    pen.hit(btn, hit);

    let baseline = y + base(PLAYER, 13.0);
    let side = if ally { crate::lang::t("我方") } else { crate::lang::t("敌方") };
    let (side, side_ink) = (side.into_owned(), if ally { US } else { THEM });
    pen.put(&side, left, baseline, Align::Left, (12.0, 600, side_ink));
    let name_x = left + 30.0;
    let rating = p.score.filter(|r| r.is_finite()).map_or_else(|| "–".into(), |r| format!("{} {}", crate::lang::t("评分"), int(Some(r))));
    let rw = pen.wide(&rating, (12.0, 500, MUTE));
    let rating_right = btn.x - 10.0;
    pen.put(&rating, rating_right, baseline, Align::Right, (12.0, 500, MUTE));

    // the room between the name's start and the rating is shared: a little under half for the ship, the rest for him
    let room = (rating_right - rw - 8.0 - name_x).max(0.0);
    let ship_room = if room >= 110.0 { (room * 0.42).clamp(30.0, 110.0) } else { 0.0 };
    let ship_x = rating_right - rw - 8.0 - ship_room;
    let ship = p.ship_name(v.prefs.zh).to_string();
    if ship_room > 0.0 {
        pen.cut(&ship, ship_x, baseline, ship_room, Align::Left, (12.0, 400, MUTE));
    }
    let name_room = (ship_x - 6.0 - name_x).max(20.0);
    pen.cut(&p.shown_name(), name_x, baseline, name_room, Align::Left, (13.0, 600, INK));
    y + PLAYER
}

/// The players of one opened local battle, both sides, bots and the user himself left out.
fn battle_players(pen: &mut Pen, bl: &Blacklist, b: &Battle, v: &View, left: f32, right: f32, mut y: f32) -> f32 {
    let mut any = false;
    for (ally, players) in [(true, &b.allies.players), (false, &b.enemies.players)] {
        for p in players {
            if p.is_self || p.status == "bot" || account(p).is_none() {
                continue;
            }
            any = true;
            y = player_row(pen, bl, p, ally, v, left + 8.0, right, y);
        }
    }
    if !any {
        pen.text("这局没有可拉黑的玩家", left + 8.0, y + base(24.0, 13.0), Align::Left, (13.0, 400, MUTE));
        y += 24.0;
    }
    y + 4.0
}

/// The whole card on 小本本: folded/it on header, the level chips and local-battle picker when on and open, then
/// the list itself. Returns its bottom.
pub(super) fn card(pen: &mut Pen, bl: &Blacklist, d: &Lists, v: &View, left: f32, top: f32, width: f32) -> f32 {
    let card = pen.card(top);
    let x0 = left + PAD;
    let xr = left + width - PAD;
    let mut y = top;

    // ── the header: fold arrow, title and count, the on/off switch at the right
    let toggle_text = if bl.enabled { crate::lang::t("已开启").into_owned() } else { crate::lang::t("已关闭").into_owned() };
    let toggle_ink = (13.0, 600, if bl.enabled { WHITE } else { MUTE });
    let tw = pen.wide(&toggle_text, toggle_ink) + 24.0;
    let toggle = Rect::new(xr - tw, top + 10.0, tw, 24.0);
    if v.hover == Some(Hit::BlFold) {
        pen.fill(left, top, width, HEAD - 2.0, 7.0, HOVER);
    }
    pen.hit(Rect::new(left, top, (toggle.x - left - 4.0).max(0.0), HEAD), Hit::BlFold);
    pen.put(if d.bl_open { "▾" } else { "▸" }, x0, top + base(HEAD, 14.0), Align::Left, (14.0, 600, MUTE));
    let title = crate::lang::t("自定义黑名单").into_owned();
    let title_ink = (16.0, 600, INK);
    let title_w = pen.wide(&title, title_ink);
    pen.put(&title, x0 + 18.0, top + base(HEAD, 16.0), Align::Left, title_ink);
    pen.put(&format!("· {}", people(bl.people.len())), x0 + 18.0 + title_w + 8.0, top + base(HEAD, 14.0), Align::Left, (14.0, 400, MUTE));
    let on_hover = v.hover == Some(Hit::BlEnabled);
    let ground = if bl.enabled {
        if on_hover { EVEN } else { THEM }
    } else if on_hover {
        Color { a: 0.18, ..INK }
    } else {
        Color { a: 0.08, ..INK }
    };
    pen.fill(toggle.x, toggle.y, toggle.w, toggle.h, 5.0, ground);
    pen.put(&toggle_text, toggle.x + toggle.w / 2.0, toggle.y + base(24.0, 13.0), Align::Center, toggle_ink);
    pen.hit(toggle, Hit::BlEnabled);
    y += HEAD;

    if !d.bl_open {
        pen.grow(card, y - top);
        return y;
    }
    if !bl.enabled {
        pen.ell("已关闭：不自动拉黑，也不在阵容里标「已拉黑」，名单保留。", x0, y + 2.0 + base(22.0, 14.0), xr - x0, Align::Left, (14.0, 400, MUTE));
        y += 2.0 + 22.0 + 12.0;
        pen.grow(card, y - top);
        return y;
    }

    pen.ell("独立于游戏黑名单和标签；在阵容里标「已拉黑」。", x0, y + 2.0 + base(22.0, 14.0), xr - x0, Align::Left, (14.0, 400, MUTE));
    y += 2.0 + 22.0 + 8.0;

    // ── the automatic rule: the level whose floor is the line under which a player is put on
    pen.text("自动拉黑：评分低于", x0, y + base(22.0, 14.0), Align::Left, (14.0, 600, INK));
    y += 22.0;
    let (mut cx, mut cy) = (x0, y);
    for level in 1..=radar_core::blacklist::LEVELS {
        let label = format!("{} {}", crate::lang::t(crate::recent::LEVEL_NAMES[usize::from(level)]), int(Some(crate::recent::PR[usize::from(level) - 1])));
        let measure_ink = (13.0, 600, THEM);
        let w = pen.wide(&label, measure_ink) + 18.0;
        if cx > x0 && cx + w > xr {
            (cx, cy) = (x0, cy + 30.0);
        }
        let r = Rect::new(cx, cy, w, 24.0);
        let hit = Hit::BlBelow(level);
        let selected = bl.below == level;
        let hover = v.hover == Some(hit);
        let (ground, ink) = if selected {
            (if hover { EVEN } else { THEM }, WHITE)
        } else {
            (Color { a: if hover { 0.16 } else { 0.08 }, ..THEM }, THEM)
        };
        pen.fill(r.x, r.y, r.w, r.h, 4.0, ground);
        pen.put(&label, r.x + r.w / 2.0, r.y + base(24.0, 13.0), Align::Center, (13.0, 600, ink));
        pen.hit(r, hit);
        cx += w + 6.0;
    }
    y = cy + 24.0 + 6.0;
    pen.ell("的玩家会被拉黑（按阵容「评分」，隐藏战绩不算）；改动立即检查当前对局。", x0, y + base(22.0, 13.0), xr - x0, Align::Left, (13.0, 400, MUTE));
    y += 22.0 + 10.0;

    // ── the local battle records: open/close the picker, or how many there are
    let local_label = if d.bl_show > 0 { crate::lang::t("收起本地对局记录").into_owned() } else { crate::lang::t("从本地对局记录添加").into_owned() };
    let local_ink = (13.0, 600, WHITE);
    let local_w = pen.wide(&local_label, local_ink) + 28.0;
    let local = Rect::new(x0, y, local_w, 30.0);
    let local_ground = if v.hover == Some(Hit::BlLocal) { EVEN } else { NOTE };
    pen.fill(local.x, local.y, local.w, local.h, 6.0, local_ground);
    pen.put(&local_label, local.x + local.w / 2.0, local.y + base(30.0, 13.0), Align::Center, local_ink);
    pen.hit(local, Hit::BlLocal);
    let summary = match d.history {
        None => Some(crate::lang::t("读取本地对局记录中…").into_owned()),
        Some(h) => Some(crate::lang::fmt("本机 {} 局", &[&h.len().to_string()])),
    };
    if let Some(said) = summary {
        let room = (local.x - 12.0 - x0 - local.w).max(0.0);
        if room > 20.0 {
            pen.ell(&said, xr, y + base(30.0, 13.0), room, Align::Right, (13.0, 400, MUTE));
        }
    }
    y += 30.0 + 8.0;

    if d.bl_show > 0 {
        match d.history {
            None => {
                pen.text("读取本地对局记录中…", x0, y + base(24.0, 14.0), Align::Left, (14.0, 400, MUTE));
                y += 24.0;
            }
            Some(h) if h.is_empty() => {
                pen.text("还没读取到本地对局记录", x0, y + base(24.0, 14.0), Align::Left, (14.0, 400, MUTE));
                y += 24.0;
            }
            Some(h) => {
                let shown = d.bl_show.min(h.len());
                for i in 0..shown {
                    let past = &h[i];
                    let b = &past.battle;
                    let open = d.bl_pick == Some(past.id.as_str());
                    let hit = Hit::BlBattle(i);
                    let row = Rect::new(left, y, width, BATTLE);
                    if open || v.hover == Some(hit) {
                        pen.fill(row.x, row.y, row.w, row.h, 5.0, HOVER);
                    }
                    pen.put(if open { "▾" } else { "▸" }, x0, y + base(BATTLE, 13.0), Align::Left, (13.0, 600, MUTE));
                    let line = format!(
                        "{} · {} · {} · {}",
                        when(&past.id, &b.date_time),
                        crate::battle::map_name(&b.map, pen.maps),
                        mode_name(&b.mode),
                        people(b.everyone().count()),
                    );
                    pen.cut(&line, x0 + 18.0, y + base(BATTLE, 14.0), xr - x0 - 18.0, Align::Left, (14.0, 500, INK));
                    pen.hit(row, hit);
                    y += BATTLE;
                    if open {
                        y = battle_players(pen, bl, b, v, x0, xr, y);
                    }
                }
                if h.len() > shown {
                    let more = crate::lang::fmt("显示更多（还有 {} 局）", &[&(h.len() - shown).to_string()]);
                    let more_ink = (13.0, 500, if v.hover == Some(Hit::BlMore) { INK } else { LINK });
                    let w = pen.wide(&more, more_ink);
                    pen.put(&more, x0, y + base(24.0, 13.0), Align::Left, more_ink);
                    pen.hit(Rect::new(x0 - 2.0, y, w + 8.0, 24.0), Hit::BlMore);
                    y += 24.0;
                }
            }
        }
        y += 6.0;
    }

    // ── the separate group itself: who is on the list, newest first, each with how and when he came in
    let list_title = crate::lang::t("名单").into_owned();
    let list_ink = (14.0, 600, INK);
    let lw = pen.wide(&list_title, list_ink);
    pen.put(&list_title, x0, y + base(22.0, 14.0), Align::Left, list_ink);
    pen.put(&people(bl.people.len()), x0 + lw + 8.0, y + base(22.0, 13.0), Align::Left, (13.0, 400, MUTE));
    y += 24.0;
    if bl.people.is_empty() {
        pen.text("还没有人。从上面的本地对局记录添加，或开启自动拉黑。", x0, y + base(24.0, 13.0), Align::Left, (13.0, 400, MUTE));
        y += 24.0;
    } else {
        for (i, (account, e)) in bl.recent().iter().enumerate() {
            if i > 0 {
                pen.hairline(x0, y, xr - x0);
            }
            let name = if e.name.is_empty() { (*account).to_string() } else { e.name.clone() };
            let name_w = (xr - x0 - 170.0).clamp(50.0, 180.0);
            let nw = pen.cut(&name, x0, y + base(ROW, 14.0), name_w, Align::Left, (14.0, 600, INK));
            let source = match e.source {
                Source::Manual => crate::lang::t("手动").into_owned(),
                Source::Auto => crate::lang::t("自动").into_owned(),
            };
            let mut said = vec![source];
            if let Some(r) = e.rating.filter(|r| r.is_finite()) {
                said.push(format!("{} {}", crate::lang::t("评分"), int(Some(r))));
            }
            if e.at > 0 {
                let date = crate::recent::local_date(e.at);
                said.push(date.get(5..).unwrap_or(&date).to_string());
            }
            let said = said.join(" · ");
            let remove = crate::lang::t("移出").into_owned();
            let rm_ink = (12.0, 500, if account.parse::<u64>().ok().is_some_and(|id| v.hover == Some(Hit::BlRemove(id))) { THEM } else { MUTE });
            let rm_w = pen.wide(&remove, rm_ink) + 14.0;
            let rm = Rect::new(xr - rm_w, y + 4.0, rm_w, 22.0);
            let from = x0 + nw + 10.0;
            pen.cut(&said, from, y + base(ROW, 13.0), (rm.x - 8.0 - from).max(0.0), Align::Left, (13.0, 400, MUTE));
            pen.put(&remove, rm.x + rm.w / 2.0, rm.y + base(22.0, 12.0), Align::Center, rm_ink);
            if let Ok(id) = account.parse::<u64>() {
                pen.hit(rm, Hit::BlRemove(id));
            }
            y += ROW;
        }
    }
    y += 12.0;
    pen.grow(card, y - top);
    y
}
